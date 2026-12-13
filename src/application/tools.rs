//! A Turn's Actions (plans/001-product-design.md "One turn through the layers"; ADR 0025): the
//! tools Ryuzi offers, the decision for each tool_use before any effect, its execution or its
//! refusal, and the loop that answers a reply's tool uses with their results in the next request
//! to the same destination. The short results keep the comparator's wording, with Ryuzi's name in
//! their identity spans; tool descriptions are Ryuzi's own.

pub mod bash;
mod read;
pub mod search;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{Map, Value};

use crate::domain::action::{Content, ToolResult, ToolUse};
use crate::domain::context::nested_reminder;
use crate::domain::permission::{
    self, Ask, Call, Decision, Denial, Grant, Mode, Places, Policy, Rule, Source,
};
use crate::domain::session::Message;
use crate::domain::turn::{Reply, TurnError};
use bash::Timeouts;
use read::Reading;
use search::{FileHits, FileQuery, Found, LineQuery, Paging, Printing};

/// A tool as the request offers it: the comparator's name and input schema (ADR 0025), with
/// Ryuzi's own description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// The input schema as JSON text.
    pub schema: &'static str,
}

/// The tools Ryuzi runs, in the comparator's order (fixtures/authorization/bash-default-deny-print.json).
pub const TOOLS: [ToolSpec; 6] = [
    ToolSpec {
        name: "Bash",
        description: "Runs a shell command in the workspace with Git Bash and returns what it \
                      printed. Describe what the command does in a few words.",
        schema: r#"{"type":"object","properties":{"command":{"type":"string","description":"The command to run"},"description":{"type":"string","description":"What the command does, in a few words"},"timeout":{"type":"number","description":"How long the command may run, in milliseconds; at most 600000"},"run_in_background":{"type":"boolean","description":"Run the command in the background: the result comes at once, and a notification when it ends"}},"required":["command"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Edit",
        description: "Replaces an exact string in a file that was read in this session: one \
                      occurrence, or every occurrence with replace_all.",
        schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"old_string":{"type":"string","description":"The text to replace"},"new_string":{"type":"string","description":"The text to put in its place"},"replace_all":{"type":"boolean","default":false,"description":"Replace every occurrence of old_string"}},"required":["file_path","old_string","new_string"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Glob",
        description: "Lists the files whose paths match a glob pattern, such as **/*.rs, least \
                      recently modified first, at most 100 of them. Searches the working \
                      directory unless a folder is given.",
        schema: r#"{"type":"object","properties":{"pattern":{"type":"string","description":"The glob pattern the paths must match"},"path":{"type":"string","description":"The folder to search; the working directory when left out"}},"required":["pattern"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Grep",
        description: "Searches the contents of files for a regular expression, as ripgrep \
                      does, and lists the files that match (the default), the matching lines \
                      with their numbers, or the number of matches in each file.",
        schema: r#"{"type":"object","properties":{"pattern":{"type":"string","description":"The regular expression to search for"},"path":{"type":"string","description":"The file or folder to search; the working directory when left out"},"glob":{"type":"string","description":"Only files whose paths match this glob, such as *.rs or *.{ts,tsx}"},"output_mode":{"type":"string","enum":["content","files_with_matches","count"],"description":"files_with_matches lists the files, content the matching lines, count the matches in each file"},"-B":{"type":"number","description":"Lines of context before each match, in content mode"},"-A":{"type":"number","description":"Lines of context after each match, in content mode"},"-C":{"type":"number","description":"Lines of context before and after each match, in content mode"},"context":{"type":"number","description":"The same as -C"},"-n":{"type":"boolean","description":"Show line numbers in content mode; on unless false"},"-i":{"type":"boolean","description":"Ignore case"},"-o":{"type":"boolean","description":"Show only the matched parts of lines, in content mode"},"type":{"type":"string","description":"Only files of this type, such as rust, py or js"},"head_limit":{"type":"number","description":"Return at most this many entries; 250 when left out, all with 0"},"offset":{"type":"number","description":"Skip this many entries first"},"multiline":{"type":"boolean","description":"Let matches span lines, with . matching line ends"}},"required":["pattern"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Read",
        description: "Reads a file and returns its lines, each numbered from 1, or a picture as \
                      an image. Give offset and limit to read part of a long file.",
        schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"offset":{"type":"integer","minimum":0,"description":"The first line to read, counted from 1"},"limit":{"type":"integer","exclusiveMinimum":0,"description":"How many lines to read"}},"required":["file_path"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Write",
        description: "Writes a file with the given content, creating it if it does not exist.",
        schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"content":{"type":"string","description":"The file's whole content"}},"required":["file_path","content"],"additionalProperties":false}"#,
    },
];

/// `call` as the comparator's input parsing leaves it, before its decision and its denial records
/// see it: the members its tool's schema names in the schema's order, a default the schema gives
/// for a missing member added in its place, then any other member as streamed (P20 differential,
/// evidence in the clearance: a streamed `{description, command}` is reported as
/// `{command, description}`, and an Edit gains `replace_all: false`). A tool Ryuzi does not run is
/// left as streamed. What the next request sends back is [`kept`].
pub fn conform(call: &ToolUse, tools: &[ToolSpec]) -> ToolUse {
    let Some(tool) = tools.iter().find(|tool| tool.name == call.name) else {
        return call.clone();
    };
    let Ok(Value::Object(schema)) = serde_json::from_str::<Value>(tool.schema) else {
        return call.clone();
    };
    let Some(Value::Object(properties)) = schema.get("properties") else {
        return call.clone();
    };
    let mut input = Map::new();
    for (name, property) in properties {
        match (call.input.get(name), property.get("default")) {
            (Some(value), _) => {
                input.insert(name.clone(), value.clone());
            }
            (None, Some(default)) => {
                input.insert(name.clone(), default.clone());
            }
            (None, None) => {}
        }
    }
    for (name, value) in &call.input {
        if !input.contains_key(name) {
            input.insert(name.clone(), value.clone());
        }
    }
    ToolUse {
        input,
        ..call.clone()
    }
}

/// The tools whose input the comparator rebuilds from its schema before its conversation keeps
/// the call. It keeps any other tool's input as streamed (P21 differential, evidence
/// aba0b5a6-2fb3-4334-aa0b-e947ca7ce4c7: a Read, Grep or Glob input streamed out of the schema's
/// order is sent back in the model's order, a Bash input in the schema's).
const REBUILT: [&str; 3] = ["Bash", "Edit", "Write"];

/// `call` as the conversation keeps it, in the reply's records and in the next request: conformed
/// for a tool whose input the comparator rebuilds, as streamed for any other. The decision and the
/// denial records take it conformed ([`run_turn`]).
pub fn kept(call: &ToolUse, tools: &[ToolSpec]) -> ToolUse {
    match REBUILT.contains(&call.name.as_str()) {
        true => conform(call, tools),
        false => call.clone(),
    }
}

/// The result a call the user refused or interrupted gets (ADR 0025).
pub const REJECTED: &str = "The user doesn't want to proceed with this tool use. The tool use \
                            was rejected (eg. if it was a file edit, the new_string was NOT \
                            written to the file). STOP what you are doing and wait for the user \
                            to tell you how to proceed.";
/// The result each later call of the same reply gets once a call was refused or interrupted: the
/// comparator's cancellation text for a tool use that did not start (static reading of its
/// bundle, chunk-apeq4vjx.js; not measured, queued for C08).
pub const CANCELLED: &str = "The user doesn't want to take this action right now. STOP what you \
                             are doing and wait for the user to tell you how to proceed.";
/// The result a tool use gets when its reply stopped for another reason than tool use, so that
/// every tool use in the history has its result: the text the comparator's request repair gives a
/// tool use without one (static reading, chunk-apeq4vjx.js `ensureToolResultPairing`; not
/// measured, queued for C08).
pub const MISSING: &str = "[Tool result missing due to internal error]";
/// The text that follows an interrupted tool call (ADR 0025).
pub const INTERRUPTED: &str = "[Request interrupted by user for tool use]";
/// How long a wait for a background command's end goes before it looks again whether to stop.
const WAIT_STEP: Duration = Duration::from_millis(50);

/// Ryuzi's own guidance after the dontAsk denial's first sentence (ADR 0025: prose sent to the
/// Provider is Ryuzi's own, to the same contract).
const DONT_ASK_GUIDANCE: &str = "You may try other tools that fit the task in an ordinary way, \
                                 but do not try to get around this denial. If the task cannot be \
                                 done without this action, stop and tell the user what you were \
                                 trying to do and why it needs this permission, and let them \
                                 decide.";

/// Cancels a running Action.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// A shell command to run: its text, the folder it runs in, and how long it may run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellCommand<'a> {
    pub command: &'a str,
    pub cwd: &'a Path,
    pub timeout: Duration,
}

/// A finished shell command: what it printed, standard output and standard error as one stream
/// in the order written (evidence c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0), its exit
/// code, and whether it was stopped, by an interrupt or at its timeout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellRun {
    pub output: String,
    pub code: Option<i32>,
    pub interrupted: bool,
    pub timed_out: bool,
}

/// A command started in the background: its ID and the file its output goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: String,
    pub file: PathBuf,
}

/// The effects of Actions, behind a port: the shell and the files.
pub trait Effects {
    /// Whether the shell the Bash tool runs is available.
    fn has_shell(&self) -> bool;
    /// Runs `command` in the shell until it ends, until its timeout passes or until `cancel` is
    /// set, when its whole process tree is ended.
    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String>;
    /// Starts `command` in the background for Session `session`, in a process tree of its own
    /// that its timeout does not end: its task, whose file gets what it prints and, when it ends,
    /// its exit code.
    fn start_task(&mut self, _command: &ShellCommand<'_>, _session: &str) -> Result<Task, String> {
        Err("Background commands are not available".to_owned())
    }
    /// A background command that ended since the last call, with its exit code; with `wait`,
    /// waits that long for one while any runs.
    fn ended_task(&mut self, _wait: Option<Duration>) -> Option<(String, i32)> {
        None
    }
    /// Saves a command's whole `output` in `folder` under a new name: the file's path.
    fn save_output(&mut self, _folder: &Path, _output: &str) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// The bytes of the file at `path`.
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>>;
    /// Writes `content` to `path`, making its folder if it is missing.
    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()>;
    /// Whether something exists at `path`.
    fn exists(&self, path: &Path) -> bool;
    /// Whether `path` is an existing directory.
    fn is_dir(&self, path: &Path) -> bool;
    /// The place an existing `path` leads to through links and junctions, when it differs.
    fn resolved(&self, path: &Path) -> Option<PathBuf>;
    /// The files a Glob listing finds, or the search program's message when it refuses.
    fn find_files(&mut self, query: &FileQuery) -> Result<Vec<Found>, String>;
    /// What a Grep search finds, or the search program's message when it refuses.
    fn search(&mut self, query: &LineQuery) -> Result<Vec<FileHits>, String>;
}

/// The files a tool's read attaches after its result, behind a port: a child folder's instruction
/// file and the rules whose paths cover the file read (ADR 0026; fixtures/context/
/// ancestor-local-user-print.json and imports-and-rules-print.json).
pub trait Attachments {
    /// The files a read of `path` attaches that were not attached before, each with its text.
    fn after_read(&mut self, path: &Path) -> Vec<(PathBuf, String)>;
}

/// What happened to a call, as records report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// The tool ran under this grant; a Bash call with its run.
    Ran {
        grant: Grant,
        shell: Option<ShellRun>,
    },
    /// The call was denied: it is listed among the run's permission denials.
    Denied,
    /// The call was refused before any permission check: an unknown or disabled tool, or input
    /// the tool cannot take.
    Refused,
    /// The user refused the call, or interrupted it.
    Rejected,
}

/// The decision for a call before any effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// It may run under this grant.
    Run(Grant),
    /// It is refused without asking: its result and how it is reported.
    Refuse(ToolResult, Report),
    /// It needs approval.
    Ask(Question),
}

/// What a call that needs approval is put to the user with: why it needs approval, and what the
/// prompt's second choice offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub ask: Ask,
    pub offer: Offer,
}

/// What a prompt's second choice does besides running the call
/// (fixtures/authorization/bash-repeat-approval-120x40.json,
/// prompt-digits-and-mode-cycle-120x40.json).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Allows this rule from now on, saved in the workspace's local settings: for a command
    /// without a path target, its first word with a wildcard, `Bash(ping *)`.
    Rule(Rule),
    /// Adds this directory to the Session's working directories, which the next request
    /// announces: for a command that changes a path in a working directory, the path when it is
    /// an existing directory, and otherwise the folder that holds it.
    Directory(PathBuf),
    /// Switches the Session to acceptEdits: for a file change, and for a read an ask rule matches
    /// (fixtures/settings/webfetch-read-ask-prompt-120x40.json, read-user-ask-accept-edits).
    AcceptEdits,
    /// Lets the Session read anything in this folder, saving nothing: for a read outside the
    /// working directories (fixtures/authorization/read-outside-prompt-120x40.json,
    /// webfetch-read-ask-prompt-120x40.json, read-outside-session).
    ReadFolder(PathBuf),
    /// Nothing: the prompt has no second choice.
    Nothing,
}

/// An answer to a call that needs approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Nobody can be asked, as in print mode: the call is denied with the reason's text.
    Unanswerable,
    /// Run it.
    Yes,
    /// Run it, and do what the question's [`Offer`] says.
    Always,
    /// Do not run it: the Turn stops, as after an interrupt.
    No,
}

impl Effects for Box<dyn Effects + Send> {
    fn has_shell(&self) -> bool {
        (**self).has_shell()
    }

    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String> {
        (**self).bash(command, cancel)
    }

    fn start_task(&mut self, command: &ShellCommand<'_>, session: &str) -> Result<Task, String> {
        (**self).start_task(command, session)
    }

    fn ended_task(&mut self, wait: Option<Duration>) -> Option<(String, i32)> {
        (**self).ended_task(wait)
    }

    fn save_output(&mut self, folder: &Path, output: &str) -> io::Result<PathBuf> {
        (**self).save_output(folder, output)
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        (**self).read(path)
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        (**self).write(path, content)
    }

    fn exists(&self, path: &Path) -> bool {
        (**self).exists(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        (**self).is_dir(path)
    }

    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        (**self).resolved(path)
    }

    fn find_files(&mut self, query: &FileQuery) -> Result<Vec<Found>, String> {
        (**self).find_files(query)
    }

    fn search(&mut self, query: &LineQuery) -> Result<Vec<FileHits>, String> {
        (**self).search(query)
    }
}

/// What a running Turn reports about its calls.
#[derive(Debug, Clone, Copy)]
pub enum Step<'a> {
    /// A call is about to run.
    Running,
    /// A call ran or was refused: its result, and how it is reported.
    Answered(&'a ToolUse, &'a ToolResult, &'a Report),
    /// The read that just ran attached these files, named relative to the working directory.
    Loaded(&'a [String]),
}

/// The rule a prompt's second choice saves for a command without a path target: its first word
/// with a wildcard, `Bash(ping *)` (fixtures/authorization/bash-repeat-approval-120x40.json). A
/// command whose text hides what it does gets none, since the rule would not allow it.
fn lasting_rule(part: &str) -> Option<Rule> {
    if permission::hidden(part) {
        return None;
    }
    let word = part.split_whitespace().next()?;
    Some(Rule {
        tool: "Bash".to_owned(),
        content: Some(format!("{word} *")),
    })
}

/// The text of the system message that announces working directories added to the Session, as
/// the comparator's next request carries it after the tool_result
/// (fixtures/authorization/bash-repeat-approval-120x40.json, the path case).
fn directories_added(dirs: &[PathBuf]) -> String {
    let mut text = "# Environment update\n - Additional working directories added:".to_owned();
    for dir in dirs {
        text.push_str(&format!("\n  - {}", dir.display()));
    }
    text
}

/// The Actions of a Session: the policy and places calls are judged against, the effects they
/// may have, the files read so far, which Edit may change, what a read attaches, how long a
/// command may run, whether the shell is interactive, the Session's ID and the folder long
/// outputs are saved in, and the background commands still running.
pub struct Actions<E: Effects> {
    policy: Policy,
    places: Places,
    effects: E,
    read: Vec<PathBuf>,
    attachments: Option<Box<dyn Attachments + Send>>,
    timeouts: Timeouts,
    interactive: bool,
    session: Option<(String, PathBuf)>,
    tasks: Vec<Started>,
}

/// A background command's end: its notice, the prompt it sends when no Turn runs, and the
/// summary that names the command and how it ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub notice: String,
    pub prompt: String,
    pub summary: String,
}

/// A background command the Actions started: its task, the call that started it and that call's
/// description.
#[derive(Debug, Clone)]
struct Started {
    task: Task,
    call: String,
    description: String,
}

impl<E: Effects> Actions<E> {
    pub fn new(policy: Policy, places: Places, effects: E) -> Actions<E> {
        Actions {
            policy,
            places,
            effects,
            read: Vec::new(),
            attachments: None,
            timeouts: Timeouts::default(),
            interactive: false,
            session: None,
            tasks: Vec::new(),
        }
    }

    /// Runs commands with `timeouts`.
    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Actions<E> {
        self.timeouts = timeouts;
        self
    }

    /// Words a background command's result for the interactive shell, and leaves the end of one
    /// during a Turn to the shell ([`Actions::notification`]) instead of the Turn.
    pub fn interactive(mut self) -> Actions<E> {
        self.interactive = true;
        self
    }

    /// Runs calls for Session `id`, saving a command's long output in `results`.
    pub fn set_session(&mut self, id: &str, results: PathBuf) {
        self.session = Some((id.to_owned(), results));
    }

    /// Whether a background command the Actions started is still running.
    pub fn running(&self) -> bool {
        !self.tasks.is_empty()
    }

    /// The notification of a background command that ended: the prompt its end sends, and its
    /// summary. With `stop`, waits for one while any runs, until `stop` says the wait is over, as
    /// print mode's Ctrl+C does: then none is returned, and the commands still running end with
    /// the Actions.
    pub fn notification(&mut self, stop: Option<&dyn Fn() -> bool>) -> Option<Notification> {
        let stopped = || stop.is_some_and(|stop| stop());
        loop {
            if stopped() {
                return None;
            }
            let wait = stop.filter(|_| self.running()).map(|_| WAIT_STEP);
            let Some((id, code)) = self.effects.ended_task(wait) else {
                match wait {
                    Some(_) => continue,
                    None => return None,
                }
            };
            let Some(at) = self.tasks.iter().position(|started| started.task.id == id) else {
                continue;
            };
            let started = self.tasks.remove(at);
            // The interrupt reaches the console's background commands too, which may end
            // before the wait sees it.
            if stopped() {
                return None;
            }
            let summary = bash::summary(&started.description, code);
            let notice = bash::notice(
                &started.task.id,
                &started.call,
                &started.task.file,
                &summary,
                code,
            );
            let prompt = bash::notification(&notice);
            return Some(Notification {
                notice,
                prompt,
                summary,
            });
        }
    }

    /// The notices of the background commands that ended while a Turn runs, in the order they
    /// ended, which the Turn's next request carries (evidence
    /// 59e84004-62b1-43e6-8509-a3f22015d2aa, o19). The interactive shell gets none: it notifies
    /// once the Turn has ended (P24-interactive.json, narrowed.interactiveNotificationTurn).
    fn ended_within_turn(&mut self) -> Vec<String> {
        if self.interactive {
            return Vec::new();
        }
        std::iter::from_fn(|| self.notification(None))
            .map(|notification| notification.notice)
            .collect()
    }

    /// Attaches what `attachments` finds after each read that runs.
    pub fn attach_with(&mut self, attachments: Box<dyn Attachments + Send>) {
        self.attachments = Some(attachments);
    }

    /// The files the read `call` that ran attaches, each with its text.
    fn after_read(&mut self, call: &ToolUse) -> Vec<(PathBuf, String)> {
        let (Some(attachments), Some(path)) = (&mut self.attachments, call.text("file_path"))
        else {
            return Vec::new();
        };
        attachments.after_read(&self.places.resolve(Path::new(path)))
    }

    /// `path` as the transcript names it: relative to the working directory when it is inside
    /// it.
    fn shown(&self, path: &Path) -> String {
        self.places
            .root()
            .and_then(|root| path.strip_prefix(root).ok())
            .unwrap_or(path)
            .display()
            .to_string()
    }

    /// Whether `path` was read, or written, in this Session, ignoring case as Windows does.
    fn was_read(&self, path: &Path) -> bool {
        self.read
            .iter()
            .any(|known| permission::same_path(known, path))
    }

    /// The question a call that needs approval for `ask` is put with: what its prompt's second
    /// choice offers. A command that changes a path outside the working directories is offered
    /// nothing lasting: its prompt is not measured.
    fn question(&self, call: &ToolUse, ask: Ask) -> Question {
        let folder = |path: &PathBuf| match self.effects.is_dir(path) {
            true => path.clone(),
            false => path
                .parent()
                .map_or_else(|| path.clone(), Path::to_path_buf),
        };
        let reading = matches!(call.name.as_str(), "Read" | "Glob" | "Grep");
        let offer = match (&ask, call.name.as_str()) {
            (Ask::ShellPath { path, .. }, _) => Offer::Directory(folder(path)),
            (Ask::Command(part), _) => lasting_rule(part).map_or(Offer::Nothing, Offer::Rule),
            (Ask::Read(path), _) => Offer::ReadFolder(folder(path)),
            // In acceptEdits, a read an ask rule matches asks with Yes and No only
            // (webfetch-read-ask-prompt-120x40.json, readAskRulePrompt.afterAcceptEdits).
            (Ask::Rule, _) if reading && self.policy.mode == Mode::AcceptEdits => Offer::Nothing,
            (Ask::Rule, _) if reading => Offer::AcceptEdits,
            (_, "Write" | "Edit") => Offer::AcceptEdits,
            _ => Offer::Nothing,
        };
        Question { ask, offer }
    }

    /// Does what an answer's offer says: saves its rule as a local one, adds its directory to the
    /// working directories, or switches to acceptEdits. Returns the grant the call then runs
    /// under, and the directory when it was new.
    fn accept(&mut self, offer: &Offer) -> (Grant, Option<PathBuf>) {
        match offer {
            Offer::Rule(rule) => {
                self.policy.allow(rule.clone(), Source::Local);
                (Grant::Rule(Source::Local), None)
            }
            Offer::Directory(dir) => {
                let added = self.places.add(dir.clone()).then(|| dir.clone());
                (Grant::Rule(Source::Session), added)
            }
            Offer::AcceptEdits => {
                self.set_mode(Mode::AcceptEdits);
                (Grant::Mode, None)
            }
            Offer::ReadFolder(dir) => {
                self.policy
                    .allow(permission::read_folder_rule(dir), Source::Session);
                (Grant::Rule(Source::Session), None)
            }
            Offer::Nothing => (Grant::Rule(Source::Session), None),
        }
    }

    pub fn mode(&self) -> Mode {
        self.policy.mode
    }

    /// The places calls are judged against.
    pub fn places(&self) -> &Places {
        &self.places
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.policy.mode = mode;
    }

    /// The tools offered: those Ryuzi runs, less any a deny rule disables, and Bash only with a
    /// shell; none without a workspace to judge calls against.
    pub fn offered(&self) -> Vec<ToolSpec> {
        if self.places.root().is_none() {
            return Vec::new();
        }
        TOOLS
            .into_iter()
            .filter(|tool| !self.policy.disables(tool.name))
            .filter(|tool| tool.name != "Bash" || self.effects.has_shell())
            .collect()
    }

    /// The decision for `call` before any effect.
    pub fn check(&self, call: &ToolUse) -> Check {
        let name = call.name.as_str();
        if !self.offered().iter().any(|tool| tool.name == name) {
            let text = match TOOLS.iter().any(|tool| tool.name == name) {
                true => format!(
                    "<tool_use_error>Error: No such tool available: {name}. {name} is disabled \
                     for this session, in subagents as well as here.</tool_use_error>"
                ),
                false => format!(
                    "<tool_use_error>Error: No such tool available: {name}</tool_use_error>"
                ),
            };
            return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused);
        }
        let invalid = || {
            let text = format!(
                "<tool_use_error>InputValidationError: {name} failed due to missing or invalid \
                 input</tool_use_error>"
            );
            Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused)
        };
        if let Err(text) = valid_numbers(call) {
            return match text {
                Some(text) => Check::Refuse(
                    ToolResult::not_run(
                        &call.id,
                        format!("<tool_use_error>{text}</tool_use_error>"),
                    ),
                    Report::Refused,
                ),
                None => invalid(),
            };
        }
        // A long first sleep is refused before any permission check, unless it runs in the
        // background (fixtures/authorization/bash-process-control-print.json).
        let background = call.input.get("run_in_background") == Some(&Value::Bool(true));
        if let (true, false, Some(text)) = (
            name == "Bash",
            background,
            call.text("command").and_then(bash::blocked),
        ) {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
            return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused);
        }
        let path = call
            .text("file_path")
            .map(|path| self.places.resolve(Path::new(path)));
        let decision = match (name, call.text("command"), path.as_deref()) {
            ("Bash", Some(command), _) => self.policy.decide(Call::Bash(command), &self.places),
            ("Write" | "Edit", _, Some(path)) => self
                .policy
                .decide(Call::Edit { tool: name, path }, &self.places),
            ("Read", _, Some(path)) => self.read_decision(path),
            ("Glob", ..) if call.text("pattern").is_some() => {
                self.read_decision(&self.glob_target(call).0)
            }
            ("Grep", ..) if call.text("pattern").is_some() => {
                self.read_decision(&self.search_target(call))
            }
            _ => return invalid(),
        };
        match decision {
            Decision::Allow(grant) => Check::Run(grant),
            Decision::Ask(ask) => Check::Ask(self.question(call, ask)),
            Decision::Deny(denial) => {
                let text = denial_text(name, &denial);
                Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
            }
        }
    }

    /// Runs `call`, which was allowed under `grant`, until it ends or `cancel` is set.
    pub fn run(&mut self, call: &ToolUse, grant: Grant, cancel: &Cancel) -> (ToolResult, Report) {
        let ran =
            |content: String, is_error: Option<bool>| ToolResult::ran(&call.id, content, is_error);
        let failed = |text: String| {
            (
                ToolResult::not_run(&call.id, format!("<tool_use_error>{text}</tool_use_error>")),
                Report::Refused,
            )
        };
        let path = call
            .text("file_path")
            .map(|path| self.places.resolve(Path::new(path)));
        match (call.name.as_str(), path) {
            ("Bash", _) => {
                let command = call.text("command").unwrap_or_default();
                let Some(cwd) = self.places.root().map(Path::to_path_buf) else {
                    return failed("No working directory to run the command in".into());
                };
                let shell = ShellCommand {
                    command,
                    cwd: &cwd,
                    timeout: self.timeouts.of(call.input.get("timeout")),
                };
                if call.input.get("run_in_background") == Some(&Value::Bool(true)) {
                    return self.start(call, &shell, grant);
                }
                match self.effects.bash(&shell, cancel) {
                    Ok(run) if run.interrupted => {
                        (ToolResult::not_run(&call.id, REJECTED), Report::Rejected)
                    }
                    Ok(run) => {
                        let result = self.shell_result(call, &shell, &run);
                        (
                            result,
                            Report::Ran {
                                grant,
                                shell: Some(run),
                            },
                        )
                    }
                    Err(error) => failed(error),
                }
            }
            // A Write over a file that was read says it updated it
            // (fixtures/authorization/write-over-and-edit-failures-print.json, existing.txt). The
            // comparator also overwrites a file the Session never read; that, and the overwrite's
            // 'Overwrite file' prompt and its preview, are P22's.
            ("Write", Some(path)) => {
                let existed = self.effects.exists(&path);
                if existed && !self.was_read(&path) {
                    return failed(
                        "File has not been read yet. Read it first before writing to it.".into(),
                    );
                }
                let content = call.text("content").unwrap_or_default();
                match self.effects.write(&path, content.as_bytes()) {
                    Ok(()) => {
                        let text = match existed {
                            true => format!(
                                "The file {} has been updated successfully.",
                                path.display()
                            ),
                            false => format!("File created successfully at: {}", path.display()),
                        };
                        self.read.push(path);
                        let text = format!(
                            "{text} (file state is current in your context — no need to Read it \
                             back)"
                        );
                        (ran(text, None), Report::Ran { grant, shell: None })
                    }
                    Err(error) => failed(error.to_string()),
                }
            }
            ("Read", Some(path)) => self.run_read(call, &path, grant),
            ("Glob", _) => self.run_glob(call, grant),
            ("Grep", _) => self.run_grep(call, grant),
            ("Edit", Some(path)) => {
                if !self.was_read(&path) {
                    return failed(
                        "File has not been read yet. Read it first before writing to it.".into(),
                    );
                }
                let old = call.text("old_string").unwrap_or_default();
                let new = call.text("new_string").unwrap_or_default();
                // The edit works on the file's bytes, so that bytes that are not UTF-8 elsewhere
                // in it are kept as they are.
                let bytes = match self.effects.read(&path) {
                    Ok(bytes) => bytes,
                    Err(error) => return failed(error.to_string()),
                };
                let all = call
                    .input
                    .get("replace_all")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                match occurrences(&bytes, old.as_bytes()) {
                    0 => failed(format!(
                        "String to replace not found in file.\nString: {old}"
                    )),
                    count if count == 1 || all => {
                        let edited = replace_bytes(&bytes, old.as_bytes(), new.as_bytes());
                        match self.effects.write(&path, &edited) {
                            Ok(()) => {
                                let text = format!(
                                    "The file {} has been updated successfully. (file state is \
                                 current in your context — no need to Read it back)",
                                    path.display()
                                );
                                (ran(text, None), Report::Ran { grant, shell: None })
                            }
                            Err(error) => failed(error.to_string()),
                        }
                    }
                    many => failed(format!(
                        "Found {many} matches of the string to replace, but replace_all is \
                         false. To replace all occurrences, set replace_all to true. To replace \
                         only one occurrence, please provide more context to uniquely identify \
                         the instance.\nString: {old}"
                    )),
                }
            }
            _ => failed(format!(
                "{} failed due to missing or invalid input",
                call.name
            )),
        }
    }

    /// The result of a command that ran: a timeout's error, exit code 143 and what it printed
    /// before, after the timeout's line; an error result for an exit code that means one, its
    /// output cut as the comparator cuts an error; or the output of a success, saved whole in
    /// the Session's folder and previewed when it is too long (fixtures/authorization/
    /// bash-failures-print.json, bash-process-control-print.json).
    fn shell_result(
        &mut self,
        call: &ToolUse,
        shell: &ShellCommand<'_>,
        run: &ShellRun,
    ) -> ToolResult {
        let failed = |code, output: &str| {
            ToolResult::ran(&call.id, bash::failure_text(code, output), Some(true))
        };
        if run.timed_out {
            let output = format!("{}\n{}", bash::timed_out(shell.timeout), run.output);
            return failed(143, &output);
        }
        let code = run.code.unwrap_or(1);
        if bash::is_error(shell.command, code) {
            return failed(code, &run.output);
        }
        let text = bash::success_text(&run.output);
        let saved = match (bash::too_long(&text), &self.session) {
            (true, Some((_, folder))) => self.effects.save_output(folder, &run.output).ok(),
            _ => None,
        };
        let text = match saved {
            Some(file) => bash::persisted(&file, &run.output, &text),
            None => text,
        };
        ToolResult::ran(&call.id, text, Some(false))
    }

    /// Starts a command in the background: its result says where its output goes, in print
    /// mode's words or the interactive shell's, and its end is notified later
    /// ([`Actions::notification`]).
    fn start(
        &mut self,
        call: &ToolUse,
        shell: &ShellCommand<'_>,
        grant: Grant,
    ) -> (ToolResult, Report) {
        let session = self.session.as_ref().map_or("", |(id, _)| id.as_str());
        match self.effects.start_task(shell, session) {
            Ok(task) => {
                let text = bash::started(&task.id, &task.file, self.interactive);
                self.tasks.push(Started {
                    task,
                    call: call.id.clone(),
                    description: call.text("description").unwrap_or(shell.command).to_owned(),
                });
                (
                    ToolResult::ran(&call.id, text, Some(false)),
                    Report::Ran { grant, shell: None },
                )
            }
            Err(error) => (
                ToolResult::not_run(
                    &call.id,
                    format!("<tool_use_error>{error}</tool_use_error>"),
                ),
                Report::Refused,
            ),
        }
    }

    /// The working directory: the project root, which relative paths start from and results are
    /// shown from.
    fn cwd(&self) -> PathBuf {
        self.places
            .root()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    /// The decision for a read of `path`, a file or a folder. A path inside a working directory
    /// that leads elsewhere through a link or a junction is judged by where it leads as well,
    /// against the working directories' own places, so that it widens nothing; the question still
    /// names the path asked for.
    fn read_decision(&self, path: &Path) -> Decision {
        let decision = self.policy.decide(Call::Read(path), &self.places);
        if decision != Decision::Allow(Grant::Workspace) {
            return decision;
        }
        let Some(resolved) = self.effects.resolved(path) else {
            return decision;
        };
        let places = Places {
            working: self
                .places
                .working
                .iter()
                .map(|dir| self.effects.resolved(dir).unwrap_or_else(|| dir.clone()))
                .collect(),
            home: self.places.home.clone(),
        };
        match self.policy.decide(Call::Read(&resolved), &places) {
            Decision::Ask(Ask::Read(_)) => Decision::Ask(Ask::Read(path.to_path_buf())),
            decision => decision,
        }
    }

    /// The folder a Glob call lists and the pattern it matches there: an absolute pattern's
    /// folder before its first wildcard and the rest of it, else the `path` given, resolved, or
    /// the working directory, with the pattern as given (static reading of the comparator's
    /// bundle, chunk-apeq4vjx.js).
    fn glob_target(&self, call: &ToolUse) -> (PathBuf, String) {
        let pattern = call.text("pattern").unwrap_or_default();
        if Path::new(pattern).is_absolute() {
            let wildcard = pattern.find(['*', '?', '[', '{']).unwrap_or(pattern.len());
            if let Some(at) = pattern[..wildcard].rfind(['/', '\\']) {
                let folder = match &pattern[..at] {
                    "" => "/".to_owned(),
                    drive if drive.len() == 2 && drive.ends_with(':') => format!("{drive}\\"),
                    folder => folder.to_owned(),
                };
                let rest = &pattern[at + 1..];
                return (self.places.resolve(Path::new(&folder)), rest.to_owned());
            }
        }
        (self.search_target(call), pattern.to_owned())
    }

    /// The file or folder a Grep call searches, or a Glob call lists: the `path` given, resolved
    /// against the working directory, or the working directory.
    fn search_target(&self, call: &ToolUse) -> PathBuf {
        match call.text("path").filter(|path| !path.is_empty()) {
            Some(path) => self.places.resolve(Path::new(path)),
            None => self.cwd(),
        }
    }

    /// The folder a search's `--glob` patterns are relative to, as the comparator's ripgrep runs in
    /// it: the working directory when `target` lies in it, else `target` when it is a folder.
    fn search_base(&self, target: &Path) -> PathBuf {
        let cwd = self.cwd();
        match target.starts_with(&cwd) || !self.effects.is_dir(target) {
            true => cwd,
            false => target.to_path_buf(),
        }
    }

    /// Whether a Read deny rule refuses `path`, which a search then leaves out of its results.
    fn read_denied(&self, path: &Path) -> bool {
        matches!(
            self.policy.decide(Call::Read(path), &self.places),
            Decision::Deny(Denial::Path)
        )
    }

    /// Runs a Read of the file at `path`: its lines from `offset` for `limit`, or the picture it
    /// holds; a folder or a missing file gives the comparator's error texts
    /// (fixtures/context/read-tool-results-print.json).
    fn run_read(&mut self, call: &ToolUse, path: &Path, grant: Grant) -> (ToolResult, Report) {
        let failed = |text: String| (ToolResult::not_run(&call.id, text), Report::Refused);
        if self.effects.is_dir(path) {
            return failed(format!(
                "EISDIR: illegal operation on a directory, read '{}'",
                path.display()
            ));
        }
        let bytes = match self.effects.read(path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return failed(format!(
                    "File does not exist. Note: your current working directory is {}.",
                    self.cwd().display()
                ))
            }
            Err(error) => return failed(error.to_string()),
        };
        self.read.push(path.to_path_buf());
        let number = |key| search::number(&call.input, key).and_then(Result::ok);
        let result = match read::read(path, &bytes, number("offset"), number("limit")) {
            Reading::Text(text) => ToolResult::ran(&call.id, text, None),
            Reading::Image(image) => ToolResult {
                image: Some(image),
                ..ToolResult::ran(&call.id, "", None)
            },
        };
        (result, Report::Ran { grant, shell: None })
    }

    /// Runs a Glob listing: the files its pattern matches, least recently modified first, at most
    /// 100 (fixtures/context/glob-tool-results-print.json). A folder given that is missing or not
    /// a folder is refused with the comparator's texts (static reading, chunk-apeq4vjx.js).
    fn run_glob(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let failed = |text: String| (ToolResult::not_run(&call.id, text), Report::Refused);
        let (target, pattern) = self.glob_target(call);
        let cwd = self.cwd();
        if let Some(given) = call.text("path").filter(|path| !path.is_empty()) {
            if !self.effects.exists(&target) {
                return failed(format!(
                    "Directory does not exist: {given}. Note: your current working directory is \
                     {}.",
                    cwd.display()
                ));
            }
            if !self.effects.is_dir(&target) {
                return failed(format!("Path is not a directory: {given}"));
            }
        }
        let query = FileQuery {
            base: self.search_base(&target),
            pattern: search::anchored(&pattern),
            target,
        };
        match self.effects.find_files(&query) {
            Ok(mut found) => {
                found.retain(|file| !self.read_denied(&file.path));
                let text = search::glob_text(found, &cwd);
                (
                    ToolResult::ran(&call.id, text, None),
                    Report::Ran { grant, shell: None },
                )
            }
            Err(message) => failed(search::rejected(&message)),
        }
    }

    /// Runs a Grep search and shapes its result for its mode
    /// (fixtures/context/grep-tool-results-print.json). A path given that is missing is refused
    /// with the comparator's text (static reading, chunk-apeq4vjx.js).
    fn run_grep(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let failed = |text: String| (ToolResult::not_run(&call.id, text), Report::Refused);
        let target = self.search_target(call);
        let cwd = self.cwd();
        if let Some(given) = call.text("path").filter(|path| !path.is_empty()) {
            if !self.effects.exists(&target) {
                return failed(format!(
                    "Path does not exist: {given}. Note: your current working directory is {}.",
                    cwd.display()
                ));
            }
        }
        let input = &call.input;
        let number = |key| {
            search::number(input, key)
                .and_then(Result::ok)
                .map(|value| usize::try_from(value).unwrap_or(usize::MAX))
        };
        let mode = match call.text("output_mode") {
            Some("content") => search::Mode::Content,
            Some("count") => search::Mode::Count,
            _ => search::Mode::Files,
        };
        // Context belongs to content mode: context, else -C, else -B and -A, as the comparator
        // hands them to ripgrep (static reading, chunk-apeq4vjx.js).
        let around = number("context")
            .filter(|lines| *lines > 0)
            .or(number("-C").or(number("context")));
        let (before, after) = match (mode, around) {
            (search::Mode::Content, Some(lines)) if lines > 0 => (lines, lines),
            (search::Mode::Content, around) => (
                number("-B").or(around).unwrap_or(0),
                number("-A").or(around).unwrap_or(0),
            ),
            _ => (0, 0),
        };
        let glob = call.text("glob").unwrap_or_default();
        let query = LineQuery {
            base: self.search_base(&target),
            pattern: call.text("pattern").unwrap_or_default().to_owned(),
            globs: search::glob_patterns(glob)
                .iter()
                .map(|pattern| search::anchored(pattern))
                .collect(),
            file_type: call
                .text("type")
                .filter(|kind| !kind.is_empty())
                .map(str::to_owned),
            case_insensitive: search::switch(input, "-i").unwrap_or(false),
            multiline: search::switch(input, "multiline").unwrap_or(false),
            only_matching: mode == search::Mode::Content
                && search::switch(input, "-o").unwrap_or(false),
            before,
            after,
            mode,
            target: target.clone(),
        };
        match self.effects.search(&query) {
            Ok(mut hits) => {
                hits.retain(|hit| !self.read_denied(&hit.path));
                let paging = Paging {
                    head_limit: number("head_limit"),
                    offset: number("offset").unwrap_or(0),
                };
                let printing = Printing {
                    numbers: search::switch(input, "-n").unwrap_or(true),
                    single_file: !self.effects.is_dir(&target),
                    context: before > 0 || after > 0,
                    cwd: &cwd,
                };
                let text = search::grep_text(mode, &hits, paging, printing);
                (
                    ToolResult::ran(&call.id, text, None),
                    Report::Ran { grant, shell: None },
                )
            }
            Err(message) => failed(search::rejected(&message)),
        }
    }
}

/// Checks a call's number inputs as the comparator's schema and checks do: Read's offset (0 or
/// more) and limit (1 or more), and Grep's context counts, as integers, a schema error when not;
/// Grep's head_limit and offset as whole numbers of 0 or more, with the comparator's message when
/// not (static reading, chunk-apeq4vjx.js).
fn valid_numbers(call: &ToolUse) -> Result<(), Option<String>> {
    let input = &call.input;
    let keys: &[(&str, u64)] = match call.name.as_str() {
        "Read" => &[("offset", 0), ("limit", 1)],
        "Grep" => &[("-B", 0), ("-A", 0), ("-C", 0), ("context", 0)],
        _ => &[],
    };
    for (key, least) in keys {
        if let Some(value) = search::number(input, key) {
            if value.is_err() || value.is_ok_and(|value| value < *least) {
                return Err(None);
            }
        }
    }
    if call.name == "Grep" {
        for key in ["head_limit", "offset"] {
            if let Some(Err(value)) = search::number(input, key) {
                let unlimited = match key {
                    "head_limit" => " Pass 0 for unlimited.",
                    _ => "",
                };
                return Err(Some(format!(
                    "{key} must be a whole number of 0 or more, got {value}.{unlimited}"
                )));
            }
        }
    }
    Ok(())
}

/// The text a denial gives the Model.
fn denial_text(tool: &str, denial: &Denial) -> String {
    match denial {
        Denial::Command(command) => {
            format!("Permission to use Bash with command {command} has been denied.")
        }
        Denial::Path => "<tool_use_error>File is in a directory that is denied by your \
                         permission settings.</tool_use_error>"
            .to_owned(),
        Denial::Plan(path) => format!("Cannot write to {} while in plan mode.", path.display()),
        Denial::DontAsk => format!(
            "Permission to use {tool} has been denied because Ryuzi is running in don't ask \
             mode. {DONT_ASK_GUIDANCE}"
        ),
    }
}

/// The text a call that needs approval gets where nobody can be asked: print mode denies it
/// (fixtures/authorization/bash-default-deny-print.json, write-default-and-accept-edits-print.json
/// and settings/permission-ask-rules-print.json).
pub fn unanswered_text(tool: &str, ask: &Ask) -> String {
    match ask {
        Ask::ShellPath {
            command,
            path,
            working,
        } => format!(
            "{command} in '{}' needs approval. The path is inside the working directories for \
             this session ('{}'), and Ryuzi asks before a shell command creates, changes or \
             removes files there.",
            path.display(),
            working.display()
        ),
        // P20 probe evidence e55720c8-0424-42ce-83e0-e30a2cce3910, with one working directory;
        // several are quoted and comma-separated by a static reading of the comparator's bundle.
        Ask::ShellOutside {
            command,
            path,
            working,
        } => {
            let working: Vec<String> = working
                .iter()
                .map(|dir| format!("'{}'", dir.display()))
                .collect();
            format!(
                "{command} in '{}' needs approval. The path is outside the working directories \
                 for this session ({}). Allowing runs the command as written.",
                path.display(),
                working.join(", ")
            )
        }
        Ask::Edit(path) => format!(
            "Ryuzi requested permissions to write to {}, but you haven't granted it yet.",
            path.display()
        ),
        Ask::Read(path) => format!(
            "Ryuzi requested permissions to read from {}, but you haven't granted it yet.",
            path.display()
        ),
        Ask::Rule | Ask::Command(_) => {
            format!("Ryuzi requested permissions to use {tool}, but you haven't granted it yet.")
        }
    }
}

/// How many times `needle` occurs in `haystack` without overlapping; none for an empty needle.
fn occurrences(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let mut count = 0;
    let mut at = 0;
    while let Some(found) = find_bytes(&haystack[at..], needle) {
        count += 1;
        at += found + needle.len();
    }
    count
}

/// `haystack` with every non-overlapping occurrence of `needle` replaced by `with`.
fn replace_bytes(haystack: &[u8], needle: &[u8], with: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(haystack.len());
    let mut at = 0;
    while let Some(found) = find_bytes(&haystack[at..], needle).filter(|_| !needle.is_empty()) {
        out.extend_from_slice(&haystack[at..at + found]);
        out.extend_from_slice(with);
        at += found + needle.len();
    }
    out.extend_from_slice(&haystack[at..]);
    out
}

/// Where `needle` first occurs in `haystack`.
fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len().max(1))
        .position(|window| window == needle)
}

/// A file's lines numbered from 1, each number and its line joined by a tab, as the Read tool
/// returns them (fixtures/settings/permission-rule-forms-print.json: 'alpha' and LF give
/// '1\talpha\n2\t').
pub fn numbered(text: &str) -> String {
    text.split('\n')
        .enumerate()
        .map(|(index, line)| format!("{}\t{line}", index + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A Turn's outcome after its tool loop.
#[derive(Debug, Clone)]
pub struct Turn {
    /// The last reply, with the usage and request count of every request of the Turn.
    pub reply: Reply,
    /// The messages the Turn added after its prompt: each reply's blocks and the results that
    /// answered its tool uses.
    pub messages: Vec<Message>,
    /// The calls that were denied, in order.
    pub denials: Vec<ToolUse>,
    /// Whether a call was refused by the user or interrupted, which stopped the Turn; its last
    /// message then holds the rejection.
    pub stopped: bool,
}

/// Runs a Turn from `messages`, the history and the prompt: sends them, and while a reply stops
/// for tool use, decides each of its calls, conformed to its tool's schema, before any effect,
/// runs or refuses it, reports it to `observe`, and sends the results with the next request,
/// followed by a system message naming any working directory an answer added, then, outside the
/// interactive shell, one with the notice of each background command that ended meanwhile,
/// which is then not notified again (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa, o19). The
/// history keeps each call as the reply gives it ([`kept`]). A call that needs approval is put to
/// `ask`. A call the user refuses, or one interrupted by `cancel`, gets the rejection, each later
/// call of the same reply gets the cancellation without running, and the Turn stops there without
/// another request.
/// Every tool use the Turn adds to the history has its result: a reply that holds tool uses but
/// stopped for another reason ends the Turn with [`MISSING`] for each.
///
/// Each message the Turn adds goes to `record` as soon as it is complete (ADR 0010, part 4): a
/// reply's blocks before any of its calls runs, which records each call's start, and each call's
/// result as soon as it has one. A message that cannot be recorded ends the Turn there, before
/// any further call or request.
pub fn run_turn<E: Effects>(
    actions: &mut Actions<E>,
    messages: &[Message],
    send: &mut dyn FnMut(&[Message]) -> Result<Reply, TurnError>,
    ask: &mut dyn FnMut(&ToolUse, &Question) -> Answer,
    observe: &mut dyn FnMut(Step<'_>),
    cancel: &Cancel,
    record: &mut dyn FnMut(&Message) -> Result<(), String>,
) -> Result<Turn, TurnError> {
    let mut record = |message: &Message| {
        record(message)
            .map_err(|why| TurnError::Failed(format!("the Session could not be recorded: {why}")))
    };
    let result =
        |result: &ToolResult| Message::UserBlocks(vec![Content::ToolResult(result.clone())]);
    let mut wire = messages.to_vec();
    let mut added = Vec::new();
    let mut denials = Vec::new();
    let mut total: Option<Reply> = None;
    loop {
        let reply = send(&wire)?;
        let calls: Vec<ToolUse> = reply
            .content
            .iter()
            .filter_map(|block| match block {
                Content::ToolUse(call) => Some(conform(call, &TOOLS)),
                _ => None,
            })
            .collect();
        let tool_use = reply.stop_reason.as_deref() == Some("tool_use");
        let blocks =
            (!reply.content.is_empty()).then(|| Message::AssistantBlocks(reply.content.clone()));
        let turn = match total.take() {
            Some(total) => total.followed_by(reply),
            None => reply,
        };
        if let Some(blocks) = &blocks {
            record(blocks)?;
        }
        added.extend(blocks.clone());
        if calls.is_empty() || !tool_use {
            if !calls.is_empty() {
                let missing = calls
                    .iter()
                    .map(|call| Content::ToolResult(ToolResult::not_run(&call.id, MISSING)))
                    .collect();
                let missing = Message::UserBlocks(missing);
                record(&missing)?;
                added.push(missing);
            }
            return Ok(Turn {
                reply: turn,
                messages: added,
                denials,
                stopped: false,
            });
        }
        total = Some(turn);
        wire.extend(blocks);
        let mut results = Vec::new();
        let mut directories = Vec::new();
        let mut stopped = false;
        for call in &calls {
            if stopped {
                let cancelled = ToolResult::not_run(&call.id, CANCELLED);
                record(&result(&cancelled))?;
                results.push(Content::ToolResult(cancelled));
                continue;
            }
            let mut run = |actions: &mut Actions<E>, grant| {
                observe(Step::Running);
                actions.run(call, grant, cancel)
            };
            let (answered, report) = match actions.check(call) {
                Check::Run(grant) => run(actions, grant),
                Check::Refuse(result, report) => (result, report),
                Check::Ask(question) => match ask(call, &question) {
                    Answer::Unanswerable => (
                        ToolResult::not_run(&call.id, unanswered_text(&call.name, &question.ask)),
                        Report::Denied,
                    ),
                    Answer::Yes => run(actions, Grant::Rule(Source::Session)),
                    Answer::Always => {
                        let (grant, added) = actions.accept(&question.offer);
                        directories.extend(added);
                        run(actions, grant)
                    }
                    Answer::No => (ToolResult::not_run(&call.id, REJECTED), Report::Rejected),
                },
            };
            record(&result(&answered))?;
            if report == Report::Denied {
                denials.push(call.clone());
            }
            observe(Step::Answered(call, &answered, &report));
            results.push(Content::ToolResult(answered));
            // A read that ran attaches what it finds after its result, in the same message, which
            // is recorded with it.
            if call.name == "Read" && matches!(report, Report::Ran { .. }) {
                let attached = actions.after_read(call);
                if !attached.is_empty() {
                    let shown: Vec<String> = attached
                        .iter()
                        .map(|(path, _)| actions.shown(path))
                        .collect();
                    let reminders: Vec<Content> = attached
                        .iter()
                        .map(|(path, text)| Content::Text(nested_reminder(path, text)))
                        .collect();
                    record(&Message::UserBlocks(reminders.clone()))?;
                    results.extend(reminders);
                    observe(Step::Loaded(&shown));
                }
            }
            stopped = report == Report::Rejected;
        }
        let mut messages = vec![Message::UserBlocks(results)];
        if !directories.is_empty() {
            let update = Message::System(directories_added(&directories));
            record(&update)?;
            messages.push(update);
        }
        if !stopped {
            for notice in actions.ended_within_turn() {
                let notice = Message::System(notice);
                record(&notice)?;
                messages.push(notice);
            }
        }
        added.extend(messages.iter().cloned());
        if stopped {
            return Ok(Turn {
                reply: total.expect("a reply"),
                messages: added,
                denials,
                stopped: true,
            });
        }
        wire.extend(messages);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::action::Outcome;
    use crate::domain::permission::Launch;
    use crate::domain::turn::{Timeline, Usage};
    use std::collections::HashMap;
    use std::time::Instant;

    /// Effects in memory: files, folders, links (a path and where it leads), a shell whose
    /// commands print nothing, and background commands, each of which ends, with exit code 0,
    /// while the next command runs.
    #[derive(Default)]
    struct Memory {
        files: HashMap<PathBuf, Vec<u8>>,
        folders: Vec<PathBuf>,
        commands: Vec<String>,
        links: Vec<(PathBuf, PathBuf)>,
        running: Vec<String>,
        ended: std::collections::VecDeque<String>,
    }

    impl Effects for &mut Memory {
        fn has_shell(&self) -> bool {
            true
        }

        fn bash(
            &mut self,
            command: &ShellCommand<'_>,
            cancel: &Cancel,
        ) -> Result<ShellRun, String> {
            self.commands.push(command.command.to_owned());
            self.ended.extend(self.running.drain(..));
            Ok(ShellRun {
                code: Some(0),
                interrupted: cancel.is_cancelled(),
                ..ShellRun::default()
            })
        }

        /// A task `b{n}`, the `n`th started, whose output goes to `D:\t\b{n}.output`.
        fn start_task(&mut self, _: &ShellCommand<'_>, _: &str) -> Result<Task, String> {
            let id = format!("b{}", self.running.len() + self.ended.len() + 1);
            self.running.push(id.clone());
            let file = PathBuf::from(format!(r"D:\t\{id}.output"));
            Ok(Task { id, file })
        }

        fn ended_task(&mut self, _: Option<Duration>) -> Option<(String, i32)> {
            self.ended.pop_front().map(|id| (id, 0))
        }

        /// The file at `path`, its name's case ignored as on Windows.
        fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
            self.files
                .iter()
                .find(|(file, _)| permission::same_path(file, path))
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }

        fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
            self.files.insert(path.to_path_buf(), content.to_owned());
            Ok(())
        }

        fn exists(&self, path: &Path) -> bool {
            self.files.contains_key(path) || self.is_dir(path)
        }

        fn is_dir(&self, path: &Path) -> bool {
            self.folders.iter().any(|folder| folder == path)
        }

        /// The path under a link, with the link's part replaced by where it leads.
        fn resolved(&self, path: &Path) -> Option<PathBuf> {
            self.links.iter().find_map(|(link, target)| {
                let rest = path.strip_prefix(link).ok()?;
                Some(target.join(rest))
            })
        }

        fn find_files(&mut self, _: &FileQuery) -> Result<Vec<Found>, String> {
            Ok(Vec::new())
        }

        fn search(&mut self, _: &LineQuery) -> Result<Vec<FileHits>, String> {
            Ok(Vec::new())
        }
    }

    fn places() -> Places {
        Places {
            working: vec![PathBuf::from(r"D:\p\ws")],
            home: None,
        }
    }

    fn call(id: &str, name: &str, input: &str) -> ToolUse {
        let serde_json::Value::Object(input) = serde_json::from_str(input).unwrap() else {
            panic!("an object")
        };
        ToolUse {
            id: id.into(),
            name: name.into(),
            input,
        }
    }

    fn reply(content: Vec<Content>, stop: &str) -> Reply {
        let now = Instant::now();
        let text = content
            .iter()
            .filter_map(|block| match block {
                Content::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        Reply {
            model: "m".into(),
            text,
            stop_reason: Some(stop.into()),
            usage: Usage {
                input_tokens: 12,
                output_tokens: 5,
                ..Usage::default()
            },
            timeline: Timeline {
                sent: now,
                first_event: now,
                first_text: None,
                finished: now,
            },
            requests: 1,
            content,
        }
    }

    /// ADR 0010, part 4: the reply that asks for a call is recorded before the call runs, and the
    /// call's result as soon as it has one, before it is reported and before the next request; a
    /// reply that cannot be recorded ends the Turn before its call runs.
    #[test]
    fn a_reply_is_recorded_before_its_actions_and_each_result_as_it_comes() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash(mkdir marker)").unwrap()],
            ..Launch::default()
        };
        let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
        let replies = || {
            vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::ToolUse(bash.clone())], "tool_use"),
            ]
        };
        let log = std::cell::RefCell::new(Vec::new());
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let mut pending = replies();
        let turn = run_turn(
            &mut actions,
            &[Message::User("Make it.".into())],
            &mut |_| {
                log.borrow_mut().push("send".to_owned());
                Ok(pending.pop().unwrap())
            },
            &mut |_, _| panic!("nothing is asked"),
            &mut |step| {
                log.borrow_mut().push(match step {
                    Step::Running => "run".to_owned(),
                    Step::Answered(..) => "answered".to_owned(),
                    Step::Loaded(..) => "loaded".to_owned(),
                })
            },
            &Cancel::default(),
            &mut |message| {
                log.borrow_mut().push(match message {
                    Message::AssistantBlocks(blocks) => format!("record reply of {}", blocks.len()),
                    Message::UserBlocks(blocks) => format!("record results of {}", blocks.len()),
                    other => format!("record {other:?}"),
                });
                Ok(())
            },
        )
        .unwrap();
        assert!(!turn.stopped);
        assert_eq!(memory.commands, ["mkdir marker"]);
        assert_eq!(
            log.into_inner(),
            [
                "send",
                "record reply of 1",
                "run",
                "record results of 1",
                "answered",
                "send",
                "record reply of 1",
            ]
        );

        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let mut pending = replies();
        let mut sent = 0;
        let failed = run_turn(
            &mut actions,
            &[Message::User("Make it.".into())],
            &mut |_| {
                sent += 1;
                Ok(pending.pop().unwrap())
            },
            &mut |_, _| panic!("nothing is asked"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Err("this process no longer owns the Session".into()),
        );
        assert_eq!(
            failed.unwrap_err(),
            TurnError::Failed(
                "the Session could not be recorded: this process no longer owns the Session".into()
            )
        );
        assert_eq!(sent, 1);
        assert!(memory.commands.is_empty(), "the call did not run");
    }

    /// A background command that ends while its Turn runs, as in the P24 parity check's o19
    /// (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa: a background echo, then a foreground
    /// 'sleep 3; echo'): outside the interactive shell, the request after the foreground call's
    /// result carries the command's notice, as it is, in a system message after that result, the
    /// journal records it, and the Turn goes on to its third request with nothing left to notify.
    /// The interactive shell's Actions leave the end to the shell, which notifies once the Turn
    /// has ended.
    #[test]
    fn a_background_commands_end_during_its_turn_is_sent_within_the_turn() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash").unwrap()],
            ..Launch::default()
        };
        let background = call(
            "t1",
            "Bash",
            r#"{"command": "echo bg", "description": "Echo in the background",
                "run_in_background": true}"#,
        );
        let foreground = call("t2", "Bash", r#"{"command": "sleep 3; echo fg"}"#);
        let summary = "Background command \"Echo in the background\" completed (exit code 0)";
        let notice = bash::notice("b1", "t1", Path::new(r"D:\t\b1.output"), summary, 0);
        for interactive in [false, true] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
            if interactive {
                actions = actions.interactive();
            }
            let mut replies = vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::ToolUse(foreground.clone())], "tool_use"),
                reply(vec![Content::ToolUse(background.clone())], "tool_use"),
            ];
            let mut sent: Vec<Vec<Message>> = Vec::new();
            let mut recorded = Vec::new();
            let turn = run_turn(
                &mut actions,
                &[Message::User("Run the commands.".into())],
                &mut |messages| {
                    sent.push(messages.to_vec());
                    Ok(replies.pop().unwrap())
                },
                &mut |_, _| panic!("nothing is asked"),
                &mut |_| {},
                &Cancel::default(),
                &mut |message| {
                    recorded.push(message.clone());
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(sent.len(), 3, "interactive: {interactive}");
            assert_eq!(turn.reply.requests, 3);
            let result_of = |message: &Message| match message {
                Message::UserBlocks(blocks) => match blocks.as_slice() {
                    [Content::ToolResult(result)] => result.tool_use_id.clone(),
                    other => panic!("{other:?}"),
                },
                other => panic!("{other:?}"),
            };
            assert_eq!(result_of(sent[1].last().unwrap()), "t1");
            let within = Message::System(notice.clone());
            match interactive {
                false => {
                    let [.., results, last] = sent[2].as_slice() else {
                        panic!("{:?}", sent[2]);
                    };
                    assert_eq!(result_of(results), "t2");
                    assert_eq!(last, &within);
                    assert_eq!(
                        turn.messages.last(),
                        Some(&Message::AssistantBlocks(vec![Content::Text(
                            "Done.".into()
                        )]))
                    );
                    assert!(turn.messages.contains(&within));
                    assert!(recorded.contains(&within));
                    assert!(!actions.running());
                    assert_eq!(actions.notification(None), None);
                }
                true => {
                    assert_eq!(result_of(sent[2].last().unwrap()), "t2");
                    assert!(!recorded.contains(&within));
                    assert!(actions.running());
                    let later = actions.notification(None).unwrap();
                    assert_eq!(later.notice, notice);
                    assert_eq!(later.prompt, bash::notification(&notice));
                }
            }
        }
    }

    /// A Bash call that needs approval in print mode: denied with the needs-approval text, the
    /// next request carries the tool_use and its result, and the Turn's reply is the second's.
    #[test]
    fn a_call_that_needs_approval_is_denied_where_nobody_can_be_asked() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(bash.clone())], "tool_use"),
        ];
        let mut sent = Vec::new();
        let turn = run_turn(
            &mut actions,
            &[Message::User("Make it.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(turn.reply.text, "Done.");
        assert_eq!(turn.reply.requests, 2);
        assert_eq!(turn.reply.usage.input_tokens, 24);
        assert_eq!(turn.denials, std::slice::from_ref(&bash));
        let result = ToolResult::not_run(
            "t1",
            r"mkdir in 'D:\p\ws\marker' needs approval. The path is inside the working directories for this session ('D:\p\ws'), and Ryuzi asks before a shell command creates, changes or removes files there.",
        );
        assert_eq!(
            sent[1],
            [
                Message::User("Make it.".into()),
                Message::AssistantBlocks(vec![Content::ToolUse(bash)]),
                Message::UserBlocks(vec![Content::ToolResult(result)]),
            ]
        );
        assert!(memory.commands.is_empty());
    }

    /// A file command whose path lies outside the working directories is denied in print mode
    /// with the comparator's outside text (P20 probe evidence e55720c8-0424-42ce-83e0-e30a2cce3910,
    /// q16), and its prompt offers nothing lasting.
    #[test]
    fn a_path_outside_the_working_directories_gets_the_outside_text() {
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let rm = call("t1", "Bash", r#"{"command": "rm ../outside.txt"}"#);
        let Check::Ask(question) = actions.check(&rm) else {
            panic!("rm outside needs approval")
        };
        assert_eq!(question.offer, Offer::Nothing);
        assert_eq!(
            unanswered_text("Bash", &question.ask),
            r"rm in 'D:\p\outside.txt' needs approval. The path is outside the working directories for this session ('D:\p\ws'). Allowing runs the command as written."
        );
        let two = Ask::ShellOutside {
            command: "mkdir".into(),
            path: PathBuf::from(r"D:\q\made"),
            working: vec![PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\ws\m")],
        };
        assert!(unanswered_text("Bash", &two).contains(r"session ('D:\p\ws', 'D:\p\ws\m')."));
    }

    /// An allowed call runs, a disabled tool is refused without a denial, and an interrupted call
    /// stops the Turn with the rejection.
    #[test]
    fn allowed_calls_run_and_an_interrupt_stops_the_turn() {
        let mut memory = Memory::default();
        let launch = Launch {
            allow: vec![Rule::parse("Bash(mkdir marker)").unwrap()],
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
        assert_eq!(
            actions.check(&bash),
            Check::Run(Grant::Rule(crate::domain::permission::Source::CliArg))
        );
        let (result, _) = actions.run(&bash, Grant::Mode, &Cancel::default());
        assert_eq!(result.content, "(Bash completed with no output)");
        assert_eq!(result.outcome, Outcome::Ran(Some(false)));
        let cancel = Cancel::default();
        cancel.cancel();
        let (result, report) = actions.run(&bash, Grant::Mode, &cancel);
        assert_eq!(result, ToolResult::not_run("t1", REJECTED));
        assert_eq!(report, Report::Rejected);
        let agent = call("t2", "Agent", r#"{"prompt": "*"}"#);
        assert!(matches!(
            actions.check(&agent),
            Check::Refuse(_, Report::Refused)
        ));
    }

    /// The input is put in its schema's order with the schema's defaults, other members after it
    /// as streamed; a tool Ryuzi does not run is left alone.
    #[test]
    fn a_calls_input_is_conformed_to_its_schema() {
        let input = |call: &ToolUse| serde_json::Value::Object(call.input.clone()).to_string();
        let bash = call(
            "t1",
            "Bash",
            r#"{"description": "d", "extra": 1, "command": "c"}"#,
        );
        assert_eq!(
            input(&conform(&bash, &TOOLS)),
            r#"{"command":"c","description":"d","extra":1}"#
        );
        let edit = call(
            "t2",
            "Edit",
            r#"{"new_string": "b", "file_path": "f", "old_string": "a"}"#,
        );
        assert_eq!(
            input(&conform(&edit, &TOOLS)),
            r#"{"file_path":"f","old_string":"a","new_string":"b","replace_all":false}"#
        );
        let glob = call("t3", "Glob", r#"{"pattern": "*", "path": "."}"#);
        assert_eq!(conform(&glob, &TOOLS), glob);
    }

    /// The history keeps a Bash, Edit or Write input conformed, and a Read, Grep or Glob input as
    /// streamed (P21 differential, evidence aba0b5a6-2fb3-4334-aa0b-e947ca7ce4c7: zx1, rx7, g2,
    /// g5 and lx8).
    #[test]
    fn the_history_keeps_only_a_rebuilt_input_conformed() {
        let input = |call: &ToolUse| serde_json::Value::Object(call.input.clone()).to_string();
        let bash = call("t1", "Bash", r#"{"description": "d", "command": "c"}"#);
        assert_eq!(
            input(&kept(&bash, &TOOLS)),
            r#"{"command":"c","description":"d"}"#
        );
        let edit = call(
            "t2",
            "Edit",
            r#"{"new_string": "b", "file_path": "f", "old_string": "a"}"#,
        );
        assert_eq!(kept(&edit, &TOOLS), conform(&edit, &TOOLS));
        let write = call("t3", "Write", r#"{"content": "x", "file_path": "f"}"#);
        assert_eq!(
            input(&kept(&write, &TOOLS)),
            r#"{"file_path":"f","content":"x"}"#
        );
        for streamed in [
            call(
                "t4",
                "Read",
                r#"{"limit": 2, "offset": 3, "file_path": "f"}"#,
            ),
            call(
                "t5",
                "Grep",
                r#"{"pattern": "p", "output_mode": "content", "-n": true, "-C": 1}"#,
            ),
            call(
                "t6",
                "Grep",
                r#"{"pattern": "p", "type": "rust", "output_mode": "content"}"#,
            ),
            call("t7", "Glob", r#"{"path": "g", "pattern": "*.txt"}"#),
        ] {
            assert_eq!(kept(&streamed, &TOOLS), streamed);
            assert_ne!(input(&conform(&streamed, &TOOLS)), input(&streamed));
        }
    }

    /// A Turn decides and records a call conformed, while the next request sends the reply's call
    /// back as the history keeps it: a Grep denied outside the workspace is listed in schema
    /// order and echoed in the model's.
    #[test]
    fn a_turn_records_the_call_conformed_and_echoes_it_as_kept() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let grep = call(
            "t1",
            "Grep",
            r#"{"path": "D:\\p\\elsewhere", "output_mode": "count", "pattern": "x"}"#,
        );
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(grep.clone())], "tool_use"),
        ];
        let mut sent = Vec::new();
        let turn = run_turn(
            &mut actions,
            &[Message::User("Count.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let names = |call: &ToolUse| call.input.keys().cloned().collect::<Vec<_>>();
        assert_eq!(turn.denials.len(), 1);
        assert_eq!(names(&turn.denials[0]), ["pattern", "path", "output_mode"]);
        assert_eq!(
            sent[1][1],
            Message::AssistantBlocks(vec![Content::ToolUse(grep)])
        );
    }

    /// A call that needs approval runs once the user says yes; a no rejects it and stops the Turn
    /// without another request.
    #[test]
    fn an_answer_runs_the_call_or_stops_the_turn() {
        let bash = call("t1", "Bash", r#"{"command": "ping -n 1 127.0.0.1"}"#);
        for (answer, requests) in [(Answer::Yes, 2), (Answer::No, 1)] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let mut replies = vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::ToolUse(bash.clone())], "tool_use"),
            ];
            let mut sent = 0;
            let turn = run_turn(
                &mut actions,
                &[Message::User("Ping.".into())],
                &mut |_| {
                    sent += 1;
                    Ok(replies.pop().unwrap())
                },
                &mut |_, question| {
                    assert_eq!(question.ask, Ask::Command("ping -n 1 127.0.0.1".into()));
                    assert_eq!(
                        question.offer,
                        Offer::Rule(Rule::parse("Bash(ping *)").unwrap())
                    );
                    answer
                },
                &mut |_| {},
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            assert_eq!(sent, requests, "{answer:?}");
            assert_eq!(turn.stopped, answer == Answer::No);
            assert!(turn.denials.is_empty());
            let ran = memory.commands.len();
            assert_eq!(ran, usize::from(answer == Answer::Yes), "{answer:?}");
            if answer == Answer::No {
                let Some(Message::UserBlocks(results)) = turn.messages.last() else {
                    panic!("{:?}", turn.messages)
                };
                assert_eq!(
                    results[0],
                    Content::ToolResult(ToolResult::not_run("t1", REJECTED))
                );
            }
        }
    }

    #[test]
    fn edit_needs_a_read_first_and_replaces_one_occurrence() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\a.txt");
        memory.files.insert(file.clone(), "alpha\n".into());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let edit = call(
            "t2",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        );
        let (result, _) = actions.run(&edit, Grant::Mode, &Cancel::default());
        assert_eq!(result.outcome, Outcome::NotRun);
        let read = call("t1", "Read", r#"{"file_path": "D:\\p\\ws\\a.txt"}"#);
        let (result, _) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(result.content, "1\talpha\n2\t");
        let (result, _) = actions.run(&edit, Grant::Mode, &Cancel::default());
        assert_eq!(
            result.content,
            r"The file D:\p\ws\a.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        assert_eq!(memory.files[&file], b"beta\n");
    }

    /// A Write of a new file says it created it; a Write over a file that was read says it updated
    /// it, as the comparator's does
    /// (fixtures/authorization/write-default-and-accept-edits-print.json;
    /// write-over-and-edit-failures-print.json, existing.txt).
    #[test]
    fn a_write_says_whether_it_created_or_updated_the_file() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\existing.txt");
        memory.files.insert(file.clone(), "old line\n".into());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let write = |id: &str, name: &str| {
            let input = format!(r#"{{"file_path": "D:\\p\\ws\\{name}", "content": "new line\n"}}"#);
            call(id, "Write", &input)
        };
        let (result, _) = actions.run(&write("t1", "note.txt"), Grant::Mode, &Cancel::default());
        assert_eq!(
            result.content,
            r"File created successfully at: D:\p\ws\note.txt (file state is current in your context — no need to Read it back)"
        );
        let read = call("t2", "Read", r#"{"file_path": "D:\\p\\ws\\existing.txt"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let (result, _) = actions.run(
            &write("t3", "existing.txt"),
            Grant::Mode,
            &Cancel::default(),
        );
        assert_eq!(result.outcome, Outcome::Ran(None));
        assert_eq!(
            result.content,
            r"The file D:\p\ws\existing.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        assert_eq!(memory.files[&file], b"new line\n");
    }

    /// An Edit replaces bytes, so bytes that are not UTF-8 elsewhere in the file are kept; a path
    /// read in another case counts as read, as Windows paths ignore case.
    #[test]
    fn edit_keeps_other_bytes_and_ignores_the_paths_case() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\a.txt");
        memory
            .files
            .insert(file.clone(), b"\xff alpha \xfe\n".to_vec());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let read = call("t1", "Read", r#"{"file_path": "D:\\P\\WS\\A.TXT"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let edit = call(
            "t2",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        );
        let (result, _) = actions.run(&edit, Grant::Mode, &Cancel::default());
        assert_eq!(result.outcome, Outcome::Ran(None), "{}", result.content);
        assert_eq!(memory.files[&file], b"\xff beta \xfe\n");
    }

    /// A shell command's text drops its output's leading blank lines and trailing whitespace, as
    /// ping's leading CRLF goes (P20 differential evidence 61488211-c61f-4abc-af5f-506be06e21b6,
    /// bash-repeat-approval-120x40); nothing printed gives the no-output text.
    #[test]
    fn a_commands_text_drops_its_leading_blank_lines() {
        let text = bash::success_text;
        assert_eq!(
            text("\r\nPinging 127.0.0.1\r\n    Minimum = 0ms\r\n"),
            "Pinging 127.0.0.1\r\n    Minimum = 0ms"
        );
        assert_eq!(text(" \n\n  indented\n"), "  indented");
        assert_eq!(text("out\nerr \n"), "out\nerr");
        assert_eq!(text("\r\n "), bash::NO_OUTPUT);
    }

    /// Once a call is refused, each later call of the same reply gets the cancellation without
    /// running or being asked about, and the history pairs every tool use with its result.
    #[test]
    fn a_refused_call_cancels_the_rest_of_its_reply() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let first = call("t1", "Bash", r#"{"command": "ping -n 1 127.0.0.1"}"#);
        let second = call("t2", "Bash", r#"{"command": "ping -n 2 127.0.0.1"}"#);
        let mut replies = vec![reply(
            vec![
                Content::ToolUse(first.clone()),
                Content::ToolUse(second.clone()),
            ],
            "tool_use",
        )];
        let mut asked = 0;
        let turn = run_turn(
            &mut actions,
            &[Message::User("Ping.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, _| {
                asked += 1;
                Answer::No
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(turn.stopped);
        assert_eq!(asked, 1);
        assert!(memory.commands.is_empty());
        assert_eq!(
            turn.messages.last(),
            Some(&Message::UserBlocks(vec![
                Content::ToolResult(ToolResult::not_run("t1", REJECTED)),
                Content::ToolResult(ToolResult::not_run("t2", CANCELLED)),
            ]))
        );
    }

    /// A reply that holds a tool use but stopped for another reason ends the Turn, with the
    /// missing-result text for each tool use, so that the next prompt's request stays valid.
    #[test]
    fn a_tool_use_in_a_reply_that_stopped_otherwise_gets_a_result() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
        let mut replies = vec![reply(vec![Content::ToolUse(bash.clone())], "max_tokens")];
        let turn = run_turn(
            &mut actions,
            &[Message::User("Make it.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, _| panic!("nothing is asked"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(!turn.stopped);
        assert_eq!(
            turn.messages,
            [
                Message::AssistantBlocks(vec![Content::ToolUse(bash)]),
                Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
                    "t1", MISSING
                ))]),
            ]
        );
        assert!(memory.commands.is_empty());
    }

    /// fixtures/authorization/bash-repeat-approval-120x40.json, the path case: choice 2 for a
    /// command that changes a path in the workspace offers the folder that holds a path not made
    /// yet, then the path itself once it is a folder; accepting it adds that folder to the
    /// working directories, and the next request carries the environment update after the
    /// result. A folder already added is not announced again.
    #[test]
    fn choice_two_for_a_path_adds_a_working_directory_and_announces_it() {
        let mut memory = Memory::default();
        let marker = PathBuf::from(r"D:\p\ws\marker");
        let mkdir = call("t1", "Bash", r#"{"command": "mkdir -p marker"}"#);
        {
            let actions = Actions::new(Policy::default(), places(), &mut memory);
            let Check::Ask(question) = actions.check(&mkdir) else {
                panic!("mkdir needs approval")
            };
            assert_eq!(question.offer, Offer::Directory(PathBuf::from(r"D:\p\ws")));
        }
        memory.folders.push(marker.clone());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let Check::Ask(question) = actions.check(&mkdir) else {
            panic!("mkdir needs approval")
        };
        assert_eq!(question.offer, Offer::Directory(marker.clone()));
        let mut replies = vec![
            reply(vec![Content::Text("Second done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(mkdir.clone())], "tool_use"),
        ];
        let mut sent = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Again.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| Answer::Always,
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let update = r"# Environment update
 - Additional working directories added:
  - D:\p\ws\marker";
        assert_eq!(sent[1].last(), Some(&Message::System(update.into())));
        assert!(matches!(sent[1][sent[1].len() - 2], Message::UserBlocks(_)));
        assert_eq!(actions.places.working.len(), 2);
        assert_eq!(
            actions.accept(&Offer::Directory(marker)),
            (Grant::Rule(Source::Session), None)
        );
    }

    /// A path inside the workspace that leads outside through a link or a junction is judged by
    /// where it leads too, so it asks as an outside read does, naming the path asked for; a link
    /// that stays inside, or a workspace reached through a link, does not ask. Glob and Grep judge
    /// the folder they search the same way.
    #[test]
    fn an_indirect_path_does_not_widen_the_working_directories() {
        let mut memory = Memory {
            links: vec![
                (PathBuf::from(r"D:\p\ws\out"), PathBuf::from(r"D:\q\secret")),
                (PathBuf::from(r"D:\p\ws\in"), PathBuf::from(r"D:\p\ws\src")),
            ],
            ..Memory::default()
        };
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let read = |path: &str| call("t1", "Read", &format!(r#"{{"file_path": {path:?}}}"#));
        let Check::Ask(question) = actions.check(&read(r"D:\p\ws\out\key.txt")) else {
            panic!("a read through the link asks")
        };
        assert_eq!(
            question.ask,
            Ask::Read(PathBuf::from(r"D:\p\ws\out\key.txt"))
        );
        assert_eq!(
            question.offer,
            Offer::ReadFolder(PathBuf::from(r"D:\p\ws\out"))
        );
        assert_eq!(
            actions.check(&read(r"D:\p\ws\in\a.txt")),
            Check::Run(Grant::Workspace)
        );
        let glob = call(
            "t2",
            "Glob",
            r#"{"pattern": "*", "path": "D:\\p\\ws\\out"}"#,
        );
        assert!(matches!(actions.check(&glob), Check::Ask(_)));
        let grep = call("t3", "Grep", r#"{"pattern": "x", "path": "..\\other"}"#);
        let Check::Ask(question) = actions.check(&grep) else {
            panic!("a search outside asks")
        };
        assert_eq!(question.ask, Ask::Read(PathBuf::from(r"D:\p\other")));
        let inside = call("t4", "Grep", r#"{"pattern": "x"}"#);
        assert_eq!(actions.check(&inside), Check::Run(Grant::Workspace));
    }

    /// The read prompt's second choice lets the Session read the folder without asking again;
    /// a read an ask rule matches offers acceptEdits, then Yes and No only once it is on.
    #[test]
    fn the_read_prompts_choices_grant_the_folder_or_accept_edits() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let outside = call("t1", "Read", r#"{"file_path": "D:\\p\\notes\\a.txt"}"#);
        let Check::Ask(question) = actions.check(&outside) else {
            panic!("an outside read asks")
        };
        assert_eq!(
            actions.accept(&question.offer).0,
            Grant::Rule(Source::Session)
        );
        assert_eq!(
            actions.check(&outside),
            Check::Run(Grant::Rule(Source::Session))
        );
        let elsewhere = call("t2", "Read", r#"{"file_path": "D:\\p\\other\\a.txt"}"#);
        assert!(matches!(actions.check(&elsewhere), Check::Ask(_)));

        let settings = permission::SourceSettings {
            ask: vec![Rule::parse("Read(src/**)").unwrap()],
            ..Default::default()
        };
        let policy = Policy::new(&Launch::default(), &[(Source::User, &settings)], true);
        let mut memory = Memory::default();
        let mut actions = Actions::new(policy, places(), &mut memory);
        let source = call("t3", "Read", r#"{"file_path": "D:\\p\\ws\\src\\a.txt"}"#);
        let Check::Ask(question) = actions.check(&source) else {
            panic!("an ask rule asks")
        };
        assert_eq!(question.offer, Offer::AcceptEdits);
        actions.accept(&question.offer);
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        let Check::Ask(question) = actions.check(&source) else {
            panic!("the ask rule still asks")
        };
        assert_eq!(question.offer, Offer::Nothing);
    }

    /// Grep's paging inputs must be whole numbers of 0 or more, with the comparator's message;
    /// Read's offset and limit fail the schema when they are not.
    #[test]
    fn number_inputs_are_checked_before_the_call() {
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let grep = call("t1", "Grep", r#"{"pattern": "x", "head_limit": -1}"#);
        assert_eq!(
            actions.check(&grep),
            Check::Refuse(
                ToolResult::not_run(
                    "t1",
                    "<tool_use_error>head_limit must be a whole number of 0 or more, got -1. \
                     Pass 0 for unlimited.</tool_use_error>"
                ),
                Report::Refused
            )
        );
        let paged = call(
            "t2",
            "Grep",
            r#"{"pattern": "x", "offset": "2", "head_limit": 0}"#,
        );
        assert_eq!(actions.check(&paged), Check::Run(Grant::Workspace));
        let read = call(
            "t3",
            "Read",
            r#"{"file_path": "D:\\p\\ws\\a.txt", "limit": 0}"#,
        );
        assert!(matches!(
            actions.check(&read),
            Check::Refuse(result, Report::Refused) if result.content.contains("InputValidationError")
        ));
    }

    /// A Read of a folder or of a missing file gives the comparator's texts as error results,
    /// a picture an image, and the offset and limit select lines.
    #[test]
    fn a_read_returns_lines_an_image_or_the_measured_errors() {
        let mut memory = Memory::default();
        memory.files.insert(
            PathBuf::from(r"D:\p\ws\a.txt"),
            b"one\ntwo\nthree\n".to_vec(),
        );
        memory.files.insert(
            PathBuf::from(r"D:\p\ws\p.png"),
            b"\x89PNG\r\n\x1a\n".to_vec(),
        );
        memory.folders.push(PathBuf::from(r"D:\p\ws\adir"));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let read = |input: &str| call("t1", "Read", input);
        let run = |actions: &mut Actions<&mut Memory>, input: &str| {
            actions
                .run(&read(input), Grant::Workspace, &Cancel::default())
                .0
        };
        let lines = run(
            &mut actions,
            r#"{"file_path": "D:\\p\\ws\\a.txt", "offset": 2, "limit": 1}"#,
        );
        assert_eq!(lines, ToolResult::ran("t1", "2\ttwo", None));
        let folder = run(&mut actions, r#"{"file_path": "D:\\p\\ws\\adir"}"#);
        assert_eq!(
            folder,
            ToolResult::not_run(
                "t1",
                r"EISDIR: illegal operation on a directory, read 'D:\p\ws\adir'"
            )
        );
        let missing = run(&mut actions, r#"{"file_path": "D:\\p\\ws\\no.txt"}"#);
        assert_eq!(
            missing,
            ToolResult::not_run(
                "t1",
                r"File does not exist. Note: your current working directory is D:\p\ws."
            )
        );
        let picture = run(&mut actions, r#"{"file_path": "D:\\p\\ws\\p.png"}"#);
        assert_eq!(picture.content, "");
        assert_eq!(
            picture.image.map(|image| image.media_type),
            Some("image/png".to_owned())
        );
    }

    /// Without a workspace to judge calls against, no tool is offered and every call is refused.
    #[test]
    fn without_a_workspace_no_tool_is_offered() {
        let mut memory = Memory::default();
        let empty = Places {
            working: vec![PathBuf::new()],
            home: None,
        };
        let actions = Actions::new(Policy::default(), empty, &mut memory);
        assert!(actions.offered().is_empty());
        let read = call("t1", "Read", r#"{"file_path": "D:\\p\\ws\\a.txt"}"#);
        assert!(matches!(
            actions.check(&read),
            Check::Refuse(_, Report::Refused)
        ));
    }
}
