//! A Turn's Actions (the original product design "One turn through the layers"; ADR 0025): the
//! tools Ryuzi offers, the decision for each tool_use before any effect, its execution or its
//! refusal, and the loop that answers a reply's tool uses with their results in the next request
//! to the same destination. The short results keep the comparator's wording, with Ryuzi's name in
//! their identity spans; tool descriptions are Ryuzi's own.

pub mod agent;
pub mod bash;
pub mod mcp;
pub mod monitor;
pub mod plan;
pub use plan::PlanEntry;
pub mod question;
mod read;
pub mod search;
mod tasks;
mod tool_search;
pub mod web_fetch;
pub mod web_search;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::hooks::{self, Completion, Meta, Verdict};
use serde_json::{Map, Value};

use crate::domain::action::{Content, ToolResult, ToolUse};
use crate::domain::command::{Catalog, Command, SkillError, SkillPrompt};
use crate::domain::context::nested_reminder;
use crate::domain::journal::PlanFileId;
pub use crate::domain::journal::INTERRUPTED;
use crate::domain::notebook::{self, CellChange, Operation, Unreadable};
use crate::domain::permission::{
    self, Ask, Call, Decision, Denial, Grant, McpServer, Mode, Places, Policy, Rule, Source,
};
use crate::domain::session::Message;
use crate::domain::turn::{Reply, TurnError};
use bash::Timeouts;
use read::Reading;
use search::{FileHits, FileQuery, Found, LineQuery, Paging, Printing, SearchResult};

/// A tool as the request offers it: the comparator's name and input schema (ADR 0025), with
/// Ryuzi's own description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    /// The input schema as JSON text.
    pub schema: &'static str,
}

/// The tools Ryuzi runs. Requests sort eligible definitions by name.
pub const TOOLS: [ToolSpec; 21] = [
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
        schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"offset":{"type":"integer","minimum":0,"description":"The first line to read, counted from 1"},"limit":{"type":"integer","exclusiveMinimum":0,"description":"How many lines to read"},"allow_large":{"type":"boolean","description":"Raise the size limit when you need the entire text file"}},"required":["file_path"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "WebFetch",
        description: "Fetches a web page and asks a helper model to answer a prompt about it. Supply a URL and say what to extract. Use offset to read on when the result names an offset.",
        schema: r#"{"type":"object","properties":{"url":{"type":"string","format":"uri","description":"The URL to fetch"},"prompt":{"type":"string","description":"What to extract from the page"},"offset":{"type":"integer","minimum":0,"description":"The character offset to read from"}},"required":["url","prompt"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "WebSearch",
        description: "Searches the web through Exa. Provide a query and optionally one domain filter.",
        schema: r#"{"type":"object","properties":{"query":{"type":"string","minLength":1},"allowed_domains":{"type":"array","items":{"type":"string"}},"blocked_domains":{"type":"array","items":{"type":"string"}}},"required":["query"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Write",
        description: "Writes a file with the given content, creating it if it does not exist.",
        schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"content":{"type":"string","description":"The file's whole content"}},"required":["file_path","content"],"additionalProperties":false}"#,
    },
    tool_search::SPEC,
    // NotebookEdit follows ToolSearch so the tools before it keep their places
    // (chunk-gdz2eg6a.js, "Edit a cell in a Jupyter notebook" and "notebook_path").
    ToolSpec {
        name: "NotebookEdit",
        description: "Changes one cell in a Jupyter notebook read in this session. Replace its \
                      source, insert a cell after it, or delete it.",
        schema: r#"{"type":"object","properties":{"notebook_path":{"type":"string","description":"Absolute path to the .ipynb file"},"cell_id":{"type":"string","description":"ID of the cell to change or insert after. Where a cell has no ID, cell-N names the cell at position N, counted from 0. Omit it to insert at the start"},"new_source":{"type":"string","description":"New cell source"},"cell_type":{"type":"string","enum":["code","markdown"],"description":"Required for an insert. On a replace it changes the cell's type"},"edit_mode":{"type":"string","enum":["replace","insert","delete"],"description":"Replace when omitted"}},"required":["notebook_path","new_source"],"additionalProperties":false}"#,
    },
    question::SPEC,
    plan::SPEC,
    plan::ENTER,
    ToolSpec {
        name: "Skill",
        description: "Loads a skill: instructions that the user, the project or a plugin prepared \
            for one kind of task. The skills that can be loaded are listed in this conversation, \
            one per line as \"- name: description\". Call this tool when the request fits a listed \
            skill, or when the user names one, also written as /name. Give the name as it is listed, \
            without a leading slash, and put what the user wrote after the name into args. The \
            result confirms the load, and the skill's instructions follow in the same message: \
            carry them out before you do anything else for the request. A skill that is not listed \
            cannot be loaded. Do not load a skill again while its instructions are still in the \
            conversation, unless the user asks for it.",
        schema: r#"{"type":"object","properties":{"skill":{"type":"string","description":"The skill's name as listed, without a leading slash"},"args":{"type":"string","description":"Arguments for the skill, as one string"}},"required":["skill"],"additionalProperties":false}"#,
    },
    agent::SPEC,
    tasks::CREATE,
    tasks::GET,
    tasks::LIST,
    tasks::UPDATE,
    bash::STOP,
    monitor::SPEC,
];

/// `call` as the comparator's input parsing leaves it, before its decision and its denial records
/// see it: the members its tool's schema names in the schema's order, a default the schema gives
/// for a missing member added in its place, then any other member as streamed (differential,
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
/// the call. It keeps any other tool's input as streamed (differential, evidence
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
/// The start of the result a call refused with the user's words gets; the words follow it
/// (fixtures/authorization/bash-prompt-amend-120x40.json, thirdRequest).
const DECLINED: &str = "The user doesn't want to proceed with this tool use. The tool use was \
                        rejected (eg. if it was a file edit, the new_string was NOT written to \
                        the file). To tell you how to proceed, the user said:\n";
/// The result a later call gets once a call was refused or interrupted, except for Writes
/// refused together (batch-no-escape-120x40.json). This is the
/// comparator's cancellation text for a tool use that did not start (static reading of its
/// bundle, chunk-apeq4vjx.js; not measured, queued for the tool tests).
pub const CANCELLED: &str = "The user doesn't want to take this action right now. STOP what you \
                             are doing and wait for the user to tell you how to proceed.";
/// The result a tool use gets when its reply stopped for another reason than tool use, so that
/// every tool use in the history has its result: the text the comparator's request repair gives a
/// tool use without one (static reading, chunk-apeq4vjx.js `ensureToolResultPairing`; not
/// measured, queued for the tool tests).
pub const MISSING: &str = "[Tool result missing due to internal error]";
/// How long a wait for a background command's end goes before it looks again whether to stop.
const WAIT_STEP: Duration = Duration::from_millis(50);

/// Ryuzi's own guidance after the dontAsk denial's first sentence (ADR 0025: prose sent to the
/// Provider is Ryuzi's own, to the same contract).
const DONT_ASK_GUIDANCE: &str = "You may try other tools that fit the task in an ordinary way, \
                                 but do not try to get around this denial. If the task cannot be \
                                 done without this action, stop and tell the user what you were \
                                 trying to do and why it needs this permission, and let them \
                                 decide.";

/// Controls a running Action. Only an interactive foreground Bash call can be moved.
#[derive(Clone, Default)]
pub struct Cancel {
    #[cfg(any(test, feature = "testing"))]
    pub steps: Option<std::sync::mpsc::Sender<(ToolStep, std::sync::mpsc::Sender<()>)>>,
    cancelled: Arc<AtomicBool>,
    dispatch: Arc<Mutex<Dispatch>>,
    interrupt: super::retry::Interrupt,
    /// Ends the Turn's running hook once the Turn is being stopped.
    hooks: super::retry::Interrupt,
    foreground: Arc<Mutex<Option<bash::Foreground>>>,
    /// A replacement cannot split a local mutation from its result, or
    /// a committed result from its notification.
    results_closed: Arc<Mutex<bool>>,
    #[cfg(any(test, feature = "testing"))]
    pub file_pause: Arc<Mutex<Option<FilePause>>>,
    #[cfg(any(test, feature = "testing"))]
    pub release_on_contention: Option<std::sync::mpsc::Sender<()>>,
}

/// The mutex orders Escape with dispatch. Only a new Turn gets a fresh stop flag.
#[derive(Default)]
struct Dispatch {
    stopping: bool,
    worker: Worker,
    returned_bash: Option<String>,
}

/// Routes cancellation to the worker or the shell's streaming-reply path.
#[derive(Default, PartialEq)]
enum Worker {
    #[default]
    Reply,
    Tools,
    Web,
    Finished,
}

#[cfg(any(test, feature = "testing"))]
pub struct FilePause {
    pub inside: bool,
    pub entered: std::sync::mpsc::Sender<()>,
    pub resume: std::sync::mpsc::Receiver<()>,
}

impl Cancel {
    fn dispatch(&self) -> MutexGuard<'_, Dispatch> {
        self.dispatch.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn stopped(&self) -> bool {
        self.dispatch().stopping
    }

    fn start(&self, worker: Worker) -> bool {
        let mut dispatch = self.dispatch();
        if dispatch.stopping {
            return false;
        }
        dispatch.worker = worker;
        true
    }

    pub fn finished(&self) {
        self.dispatch().worker = Worker::Finished;
    }

    /// A second Escape cannot replace a Turn that is already stopping.
    /// Return false when the shell needs to withdraw or replace it.
    pub fn escape(&self, keep_reply: bool, replace: bool) -> bool {
        let mut dispatch = self.dispatch();
        if dispatch.stopping || dispatch.worker == Worker::Finished {
            return true;
        }
        if dispatch.worker == Worker::Reply && keep_reply && !replace {
            return true;
        }
        dispatch.stopping = true;
        if dispatch.worker == Worker::Reply {
            return false;
        }
        self.cancel();
        self.hooks.set();
        if dispatch.worker == Worker::Web {
            drop(dispatch);
            self.interrupt.set();
        }
        !replace
    }

    /// What interrupts the Turn's tool hooks: set when Escape stops the Turn's calls and when
    /// its results are closed.
    pub fn hooks(&self) -> &super::retry::Interrupt {
        &self.hooks
    }

    pub fn can_move(&self, id: &str) -> bool {
        self.foreground()
            .as_ref()
            .is_some_and(|shell| shell.call == id)
            || self.dispatch().returned_bash.as_deref() == Some(id)
    }

    pub fn close_results(&self) {
        // A hook that runs under the result guard ends first, so that the guard is given up.
        self.hooks.set();
        #[cfg(any(test, feature = "testing"))]
        if let Some(release) = &self.release_on_contention {
            if self.results_closed.try_lock().is_err() {
                release.send(()).unwrap();
            }
        }
        *self
            .results_closed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = true;
    }

    fn begin_result(&self) -> Result<MutexGuard<'_, bool>, TurnError> {
        let closed = self
            .results_closed
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if *closed {
            return Err(TurnError::Failed("Turn replaced".into()));
        }
        Ok(closed)
    }

    #[cfg(any(test, feature = "testing"))]
    fn pause_file(&self, inside: bool) {
        let pause = self
            .file_pause
            .lock()
            .unwrap()
            .take_if(|p| p.inside == inside);
        if let Some(pause) = pause {
            pause.entered.send(()).unwrap();
            pause
                .resume
                .recv_timeout(std::time::Duration::from_secs(10))
                .unwrap();
        }
    }

    pub fn with_interrupt(interrupt: super::retry::Interrupt) -> Self {
        Self {
            interrupt,
            ..Self::default()
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || self.interrupt.is_set()
    }

    pub fn foreground(&self) -> MutexGuard<'_, Option<bash::Foreground>> {
        self.foreground
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn background(&self, id: &str, after: bash::AfterMove) {
        self.try_background(id, after);
    }

    /// An exit can win the race with the trailing Escape. If the batch
    /// has already advanced, the caller must route that key normally.
    pub fn try_background(&self, id: &str, after: bash::AfterMove) -> bool {
        let mut foreground = self.foreground();
        if let Some(shell) = foreground.as_mut().filter(|shell| shell.call == id) {
            if shell.requested != Some(bash::AfterMove::Interrupt) {
                shell.requested = Some(after);
                if after == bash::AfterMove::Interrupt {
                    self.dispatch().stopping = true;
                }
            }
            return true;
        }
        if after == bash::AfterMove::Interrupt {
            drop(foreground);
            let mut current = self.dispatch();
            if current.returned_bash.as_deref() == Some(id) {
                current.stopping = true;
                return true;
            }
        }
        false
    }
}

/// A shell command to run: its text, the folder it runs in, and how long it may run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellCommand<'a> {
    pub command: &'a str,
    pub cwd: &'a Path,
    pub timeout: Duration,
    /// Call and Session IDs for an interactive command the user can move.
    pub interactive: Option<(&'a str, &'a str)>,
}

/// A command moved to the background, or a finished command's output as one stream
/// in the order written (evidence c7818a7c-6b52-4d85-a8b2-22bb28389765, batch b0), its exit
/// code, and whether it was stopped, by an interrupt or at its timeout.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellRun {
    pub moved: Option<Task>,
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
    /// The explicit HOME the shell will start with, if known.
    fn shell_home(&self) -> Option<&str> {
        None
    }
    /// Runs `command` until it ends, times out or is cancelled, ending its process tree.
    /// A manual move instead returns the task that now owns the live process tree.
    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String>;
    /// Starts `command` in the background for Session `session`, in a process tree of its own
    /// that its timeout does not end: its task, whose file gets what it prints and, when it ends,
    /// its exit code.
    fn start_task(&mut self, _command: &ShellCommand<'_>, _session: &str) -> Result<Task, String> {
        Err("Background commands are not available".to_owned())
    }
    /// Starts `command` as [`Effects::start_task`] does, to be watched: its standard output goes
    /// to its task's file and, as it is read, to `watch`, and its standard error goes to the file
    /// alone, each line after `[stderr] `. From then on the command is kept by `watch`: it is
    /// stopped, as [`Effects::stop_task`] stops it, as soon as the watch says so
    /// ([`monitor::Watch::look`]), whatever the Actions are busy with, and a later
    /// [`Effects::stop_task`] for it reports that stop.
    fn start_monitor(
        &mut self,
        _command: &ShellCommand<'_>,
        _session: &str,
        _watch: &monitor::Shared,
    ) -> Result<Task, String> {
        Err("Background commands are not available".to_owned())
    }
    /// Creates the empty file a background sub-agent names as its output, `{id}.output` in the
    /// folder that holds the output of the background commands Session `session` starts in
    /// `cwd`: its path.
    fn agent_output(&mut self, _id: &str, _cwd: &Path, _session: &str) -> Result<PathBuf, String> {
        Err("There is no folder for a background task's output".to_owned())
    }
    /// A background command that ended since the last call, with its exit code; with `wait`,
    /// waits that long for one while any runs.
    fn ended_task(&mut self, _wait: Option<Duration>) -> Option<(String, i32)> {
        None
    }
    fn stop_task(&mut self, _id: &str) -> bool {
        false
    }
    /// Release a departing Session's background output once all its Tasks have ended.
    fn remove_task_output(&mut self, _session: &str) {}
    /// Saves a command's whole `output` in `folder` under a new name: the file's path.
    fn save_output(&mut self, _folder: &Path, _output: &str) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn save_mcp_png(&mut self, _folder: &Path, _server: &str, _data: &[u8]) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    fn save_mcp_json(&mut self, _folder: &Path, _id: &str, _data: &[u8]) -> io::Result<PathBuf> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// The bytes of the file at `path`.
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>>;
    /// The size and reader for the same open file, for a bounded Read.
    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)>;
    /// Writes `content` to `path`, making its folder if it is missing.
    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()>;
    /// Create exclusively or replace the expected file. Return the writer's identity.
    fn write_plan(
        &mut self,
        _path: &Path,
        _content: &[u8],
        _replace: Option<PlanFileId>,
    ) -> io::Result<PlanFileId> {
        Err(io::ErrorKind::Unsupported.into())
    }
    /// Inspect a plan path without following redirects. None means unsafe or unknown.
    fn plan_entry(&self, _path: &Path) -> Option<PlanEntry> {
        None
    }
    fn read_plan(&mut self, path: &Path, owner: PlanFileId) -> Option<Vec<u8>> {
        match self.plan_entry(path)? {
            PlanEntry::File { id, .. } if id == owner => self.read(path).ok(),
            _ => None,
        }
    }
    /// Whether something exists at `path`.
    fn exists(&self, path: &Path) -> bool;
    /// Check the output entry itself, without following even a dangling link.
    fn missing_or_regular_file(&self, _path: &Path) -> bool {
        false
    }
    /// Whether `path` is an existing directory.
    fn is_dir(&self, path: &Path) -> bool;
    /// The place an existing `path` leads to through links and junctions, when it differs.
    fn resolved(&self, path: &Path) -> Option<PathBuf>;
    /// Resolve an operand, including its existing ancestors. A working
    /// directory must exist. None means the path cannot be judged safely.
    fn bash_path(&self, _path: &Path, _directory: bool) -> Option<PathBuf> {
        None
    }
    /// The files a Glob listing finds, or the search program's message when it refuses.
    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String>;
    /// What a Grep search finds, or the search program's message when it refuses.
    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String>;
    /// A checked query released by the WebSearch permission decision.
    fn web_search(
        &mut self,
        _search: &web_search::Search<'_>,
        _interrupt: &super::retry::Interrupt,
    ) -> Result<Vec<web_search::Hit>, String> {
        Err("WebSearch is unavailable.".into())
    }
    /// A page requested by an allowed WebFetch Action.
    fn fetch(
        &mut self,
        _fetch: &web_fetch::Fetch<'_>,
        _results: Option<&Path>,
        _cancel: &Cancel,
    ) -> web_fetch::Fetched {
        web_fetch::Fetched::Error("WebFetch is unavailable.".into())
    }
}

/// The files a tool's read attaches after its result, behind a port: a child folder's instruction
/// file and the rules whose paths cover the file read (ADR 0026; fixtures/context/
/// ancestor-local-user-print.json and imports-and-rules-print.json).
pub trait Attachments {
    /// Forget files attached by Reads in the previous Session.
    fn clear_session(&mut self);
    /// The files a read of `path` attaches that were not attached before, each with its text.
    fn after_read(&mut self, path: &Path) -> Vec<(PathBuf, String)>;
}

/// What happened to a call, as records report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// The tool ran under this grant; a Bash call with its run, a Write or an Edit with the
    /// change it made.
    Ran {
        grant: Grant,
        shell: Option<ShellRun>,
        change: Option<Change>,
    },
    /// Service requests for the transcript, separate from Provider usage.
    Searched { grant: Grant, requests: u64 },
    Mcp {
        grant: Grant,
        blocks: Option<Vec<Value>>,
        plain_error: bool,
    },
    /// WebFetch received a page and reported its response metadata.
    Fetched {
        grant: Grant,
        receipt: web_fetch::Receipt,
    },
    /// The call was denied: it is listed among the run's permission denials.
    Denied,
    /// A redirection denial also names the source of the file rule in the shell.
    RedirectionDenied(Source),
    /// The call was refused before any permission check: an unknown or disabled tool, or input
    /// the tool cannot take.
    Refused,
    /// The user refused the call, or interrupted it.
    Rejected,
    /// The user refused the call and said what to do instead; the Turn goes on.
    Declined,
}

/// The decision for a call before any effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Check {
    /// Only a disabled skill has a known command to include in the transcript.
    RefuseSkill {
        result: ToolResult,
        disabled: bool,
    },
    /// It may run under this grant.
    Run(Grant),
    /// It is refused without asking: its result and how it is reported.
    Refuse(ToolResult, Report),
    /// Plan or dontAsk refused the call independently of deny rules.
    ModeDenied(ToolResult),
    /// It needs approval.
    Ask(Question),
    Collect(Vec<question::Item>),
    ApprovePlan(plan::Approval),
}

pub enum Inquiry<'a> {
    Permission(&'a Question),
    Collect(&'a [question::Item]),
    Plan(&'a plan::Approval),
}

/// What a call that needs approval is put to the user with: why it needs approval, what the
/// prompt's second choice offers, and the change a Write or an Edit would make, which its prompt
/// previews.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub mode_revision: u64,
    pub ask: Ask,
    pub offer: Offer,
    pub change: Option<Change>,
}

/// A file change a Write, Edit or NotebookEdit proposes: its file, the bytes before it (none when
/// the file does not exist) and after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: PathBuf,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
    /// The cell to preview instead of the notebook's entire JSON document.
    pub cell: Option<Box<CellChange>>,
}

impl Change {
    /// Redraw a successful call from its saved input and checkpoint, including
    /// the last turn with no following snapshot (rewind-edges-120x40.json, clear).
    pub fn recorded(call: &ToolUse, path: PathBuf, before: Option<Vec<u8>>) -> Option<Self> {
        let after = match call.name.as_str() {
            "Write" => call.text("content")?.as_bytes().to_vec(),
            "Edit" => {
                let old = call.text("old_string")?;
                let new = call.text("new_string")?;
                let bytes = before.as_deref().unwrap_or_default();
                let text = EditText::of(bytes);
                if old.is_empty() {
                    if !String::from_utf8_lossy(bytes).trim().is_empty() {
                        return None;
                    }
                    text.saved(new.as_bytes().to_vec())
                } else {
                    let all = call.input.get("replace_all").and_then(Value::as_bool) == Some(true);
                    let count = text.occurrences(old);
                    if count == 0 || (count > 1 && !all) {
                        return None;
                    }
                    text.replaced(old, new)
                }
            }
            _ => return None,
        };
        (before.as_ref() != Some(&after)).then_some(Self {
            path,
            before,
            after,
            cell: None,
        })
    }
}

/// What running a Write or an Edit makes of its file: the change, and the note its result ends
/// with; or nothing written, with the text the call fails with.
enum Applying {
    Make(Change, &'static str),
    Stale(String),
}

/// What a Read or an Edit of a file that does not exist fails with, before the working directory
/// and a full stop (fixtures/context/read-tool-results-print.json).
pub const MISSING_FILE: &str = "File does not exist. Note: your current working directory is";

/// The input check an Edit whose old_string equals its new_string fails, before anything else
/// about its file is looked at (fixtures/authorization/edit-write-remaining-print.json).
const NO_CHANGE: &str = "No changes to make: old_string and new_string are exactly the same.";

/// Whether the Edit `call` changes nothing: its old_string equals its new_string.
fn unchanged(call: &ToolUse) -> bool {
    call.text("old_string").unwrap_or_default() == call.text("new_string").unwrap_or_default()
}

/// Edit checks the literal suffix, unlike Read. An empty old_string requests creation
/// (fixtures/authorization/notebook-edit-write-tools-print.json, chunk-pxyy77ek.js).
fn check_edit_path(path: &Path, old: &str) -> Result<(), String> {
    if !old.is_empty() && path.to_string_lossy().ends_with(".ipynb") {
        return Err("File is a Jupyter Notebook. Use the NotebookEdit to edit this file.".into());
    }
    Ok(())
}

/// The input check an Edit fails whose old_string the file holds `count` times without
/// replace_all (fixtures/authorization/write-over-and-edit-failures-print.json).
fn many_matches(count: usize, old: &str) -> String {
    format!(
        "Found {count} matches of the string to replace, but replace_all is false. To replace \
         all occurrences, set replace_all to true. To replace only one occurrence, please \
         provide more context to uniquely identify the instance.\nString: {old}"
    )
}

/// Before the prompt, a Write or an Edit that no longer applies fails this input check. An
/// Edit that still applies carries [`MODIFIED`] instead (measured on 2026-12-14, cases
/// changed-write, changed-edit-gone and changed-edit).
const CHANGED_SINCE_READ: &str = "File has been modified since read, either by the user or by a \
                                  linter. Read it again before attempting to write it.";

/// The result of a Write whose file changed on disk while its prompt was open, and of an Edit of
/// a file the Session read whose old_string is gone since, which write nothing (the comparator at
/// 120x40, evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, cases stale-write and stale-edit-read).
const STALE: &str =
    "File content has changed since it was last read. This commonly happens when a \
                     linter or formatter run via Bash rewrites the file. Call Read on this file to \
                     refresh, then retry the edit.";

/// The result of an Edit of a file the Session never read whose old_string is gone since its
/// prompt opened (evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, case stale-edit).
const NOT_APPLIED: &str = "String not found in file. Failed to apply edit.";

/// The input check a Write or an Edit of an existing file the Session never read fails where the
/// Session may not read that file without asking (fixtures/settings/add-dir-120x40-and-print.json,
/// print-accept-edits-not-added, its Edit).
pub const NOT_READ: &str = "File has not been read yet. Read it first before writing to it.";

/// The first input check of a NotebookEdit: a path whose extension is not exactly '.ipynb', a
/// folder, a missing file and an empty path among them
/// (fixtures/authorization/notebook-edit-more-print.json, paths).
const NOT_A_NOTEBOOK_PATH: &str = "File must be a Jupyter notebook (.ipynb file). For editing \
                                   other file types, use the FileEdit tool.";

/// What a Read of a notebook with no cells returns
/// (fixtures/authorization/notebook-edit-more-print.json, read-valid, nocells.ipynb).
const NO_CELLS: &str = "(Read completed with no output)";

/// The note a Write's result, and an Edit's of a file fully in context, ends with
/// (fixtures/authorization/write-over-and-edit-failures-print.json).
const CURRENT: &str = " (file state is current in your context — no need to Read it back)";

/// The note an Edit's result ends with when the file the Session read changed before its prompt
/// (measured on 2026-12-14, case changed-edit) or while it was open (evidence
/// ff0687ae-07e4-4d0a-95fc-ca48abef8fc2, case stale-edit-read-kept).
const MODIFIED: &str = " (note: the file had been modified on disk since you last read it — the \
                        edit applied cleanly, but the file contains other changes not in your \
                        context. Read it before edits that depend on surrounding content.)";

/// What a prompt's second choice does besides running the call
/// (fixtures/authorization/bash-repeat-approval-120x40.json,
/// prompt-digits-and-mode-cycle-120x40.json).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Allows this rule from now on, saved in the workspace's local settings: for a command
    /// without a path target, its first word with a wildcard (`Bash(ping *)`), or its first two
    /// plain words (`Bash({w1} {w2} *)`, fixtures/authorization/prompt-choice-wrap-120x40-80x24.json).
    Rule(Rule),
    /// Adds this directory to the Session's working directories, which the next request
    /// announces: for a command that changes a path in a working directory, the path when it is
    /// an existing directory, and otherwise the folder that holds it.
    Directory(PathBuf),
    /// Switches the Session to acceptEdits: for a file change, and for a read an ask rule matches
    /// (fixtures/settings/webfetch-read-ask-prompt-120x40.json, read-user-ask-accept-edits).
    AcceptEdits,
    /// The same switch offered at a workspace file prompt after launching in plan mode.
    AcceptEditsFromPlan,
    /// Switches the Session to acceptEdits and adds this folder to its working directories: for
    /// a file change outside them, the folder that holds the file
    /// (fixtures/authorization/edit-write-remaining-120x40.json, its outside Write).
    AcceptEditsIn(PathBuf),
    /// Adds this folder to the Session's working directories: for a file change outside them
    /// in acceptEdits, the folder that holds the file
    /// (fixtures/settings/add-dir-120x40-and-print.json, writeOutsideAddedDir).
    SessionFolder(PathBuf),
    /// Lets the Session read anything in this folder, saving nothing: for a read outside the
    /// working directories (fixtures/authorization/read-outside-prompt-120x40.json,
    /// webfetch-read-ask-prompt-120x40.json, read-outside-session).
    ReadFolder(PathBuf),
    /// Nothing: the prompt has no second choice.
    Nothing,
}

/// A reply to one pending call. A selection cannot grant permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Selected(Vec<(String, Vec<String>)>),
    Chat(Vec<(String, Vec<String>)>),
    /// The shell completed this EnterPlanMode call when the person chose Yes.
    PlanEntered,
    /// The plan dialog approved the plan and switched the Session's mode on the shell side.
    PlanApproved {
        mode: Mode,
        feedback: Option<String>,
    },
    /// Nobody can be asked, as in print mode: the call is denied with the reason's text.
    Unanswerable,
    /// Run it.
    Yes,
    /// Run it, and send these words of the user's after its result (Tab to amend on Yes).
    YesWith(String),
    /// The shell already applied the offer in input order.
    Granted(Grant, Option<PathBuf>),
    /// The mode changed before this question was shown.
    Recheck,
    /// Do not run it: the Turn stops, as after an interrupt.
    No,
    /// Do not run it, and give the Model these words of the user's as the reason; the Turn goes
    /// on (Tab to amend on No).
    NoWith(String),
}

impl Effects for Box<dyn Effects + Send> {
    fn has_shell(&self) -> bool {
        (**self).has_shell()
    }

    fn shell_home(&self) -> Option<&str> {
        (**self).shell_home()
    }

    fn bash(&mut self, command: &ShellCommand<'_>, cancel: &Cancel) -> Result<ShellRun, String> {
        (**self).bash(command, cancel)
    }

    fn start_task(&mut self, command: &ShellCommand<'_>, session: &str) -> Result<Task, String> {
        (**self).start_task(command, session)
    }

    fn start_monitor(
        &mut self,
        command: &ShellCommand<'_>,
        session: &str,
        watch: &monitor::Shared,
    ) -> Result<Task, String> {
        (**self).start_monitor(command, session, watch)
    }

    fn agent_output(&mut self, id: &str, cwd: &Path, session: &str) -> Result<PathBuf, String> {
        (**self).agent_output(id, cwd, session)
    }

    fn ended_task(&mut self, wait: Option<Duration>) -> Option<(String, i32)> {
        (**self).ended_task(wait)
    }

    fn stop_task(&mut self, id: &str) -> bool {
        (**self).stop_task(id)
    }

    fn remove_task_output(&mut self, session: &str) {
        (**self).remove_task_output(session);
    }

    fn save_output(&mut self, folder: &Path, output: &str) -> io::Result<PathBuf> {
        (**self).save_output(folder, output)
    }
    fn save_mcp_png(&mut self, folder: &Path, server: &str, data: &[u8]) -> io::Result<PathBuf> {
        (**self).save_mcp_png(folder, server, data)
    }
    fn save_mcp_json(&mut self, folder: &Path, id: &str, data: &[u8]) -> io::Result<PathBuf> {
        (**self).save_mcp_json(folder, id, data)
    }

    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
        (**self).read(path)
    }

    fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
        (**self).open_read(path)
    }

    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
        (**self).write(path, content)
    }

    fn write_plan(
        &mut self,
        path: &Path,
        content: &[u8],
        replace: Option<PlanFileId>,
    ) -> io::Result<PlanFileId> {
        (**self).write_plan(path, content, replace)
    }

    fn plan_entry(&self, path: &Path) -> Option<PlanEntry> {
        (**self).plan_entry(path)
    }

    fn read_plan(&mut self, path: &Path, owner: PlanFileId) -> Option<Vec<u8>> {
        (**self).read_plan(path, owner)
    }

    fn exists(&self, path: &Path) -> bool {
        (**self).exists(path)
    }

    fn missing_or_regular_file(&self, path: &Path) -> bool {
        (**self).missing_or_regular_file(path)
    }

    fn is_dir(&self, path: &Path) -> bool {
        (**self).is_dir(path)
    }

    fn resolved(&self, path: &Path) -> Option<PathBuf> {
        (**self).resolved(path)
    }

    fn bash_path(&self, path: &Path, directory: bool) -> Option<PathBuf> {
        (**self).bash_path(path, directory)
    }

    fn find_files(&mut self, query: &FileQuery) -> Result<SearchResult<Found>, String> {
        (**self).find_files(query)
    }

    fn search(&mut self, query: &LineQuery) -> Result<SearchResult<FileHits>, String> {
        (**self).search(query)
    }

    fn web_search(
        &mut self,
        search: &web_search::Search<'_>,
        interrupt: &super::retry::Interrupt,
    ) -> Result<Vec<web_search::Hit>, String> {
        (**self).web_search(search, interrupt)
    }

    fn fetch(
        &mut self,
        fetch: &web_fetch::Fetch<'_>,
        results: Option<&Path>,
        cancel: &Cancel,
    ) -> web_fetch::Fetched {
        (**self).fetch(fetch, results, cancel)
    }
}

/// What a running Turn reports about its calls.
#[derive(Debug)]
pub enum Step<'a> {
    /// The call with this ID is about to run.
    Running(&'a str),
    /// A TaskStop call ended this background command; the call's own Answered follows.
    Stopped(&'a Background),
    /// A Bash or Monitor call of the main conversation started this background command, or its
    /// Agent call launched this sub-agent in the background; the call's own Answered follows.
    Began(&'a Background),
    /// A background command ended by itself, or a monitor was stopped at its timeout, and that
    /// was taken up: the notification the Turn's next request, or else a Turn of its own,
    /// delivers. A background sub-agent ended: its notification is the prompt of a Turn of its
    /// own.
    Ended(&'a Notification),
    /// A call ran or was refused: its result, and how it is reported.
    Answered(&'a ToolUse, &'a ToolResult, &'a Report),
    /// The read that just ran attached these files, named relative to the working directory.
    Loaded(&'a str, &'a [String]),
    /// The interactive Turn is ready to send its results. Take submitted
    /// prompts only here, after all the calls have been decided.
    TakePrompts(&'a mut Result<Vec<WaitingPrompt>, String>),
}

/// A prompt joining the tool results and the hook notes that follow the batch.
#[derive(Debug)]
pub struct WaitingPrompt {
    pub block: Content,
    pub notes: Vec<Message>,
}

// fixtures/sessions/waiting-prompts-120x40.json. The journal keeps the same
// UserBlocks as the request. Only the transcript removes the wrapper.
const WAITING_PREFIX: &str = "The user sent a new message while you were working:\n";
const WAITING_SUFFIX: &str = "\n\nThis is how Ryuzi surfaces messages the user sends mid-turn — \
    within the running turn, often alongside the next tool result, rather than as a separate \
    conversation turn. Address the message above as you continue this turn.";

pub fn waiting_blocks(prompts: &[String]) -> Vec<Content> {
    prompts
        .iter()
        .enumerate()
        .map(|(i, prompt)| {
            let end = if i + 1 == prompts.len() { "" } else { "\n" };
            Content::Text(format!("{WAITING_PREFIX}{prompt}{WAITING_SUFFIX}{end}"))
        })
        .collect()
}

pub fn delivered_prompt(text: &str) -> Option<&str> {
    let body = text.strip_prefix(WAITING_PREFIX)?;
    body.strip_suffix('\n')
        .unwrap_or(body)
        .strip_suffix(WAITING_SUFFIX)
}

/// Whether `word` is a plain command or subcommand word (neither a flag nor a path, URL, quote,
/// assignment or wildcard) eligible for the measured two-word Bash prefix rule.
fn plain_prefix_word(word: &str) -> bool {
    !word.is_empty()
        && !word.starts_with('-')
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

/// The rule a prompt's second choice saves for a command without a path target: its first word
/// with a wildcard (`Bash(ping *)`, fixtures/authorization/bash-repeat-approval-120x40.json), or
/// its first two words when a single command begins with two plain words separated by a space
/// (`Bash({w1} {w2} *)`, fixtures/authorization/prompt-choice-wrap-120x40-80x24.json; comparator
/// `d9s`/`eMr`/`tMr` in `chunk-apeq4vjx.js`). A command whose text hides what it does gets none,
/// since the rule would not allow it.
fn lasting_rule(part: &str, single_command: bool) -> Option<Rule> {
    if permission::hidden(part) {
        return None;
    }
    let first = part.split_whitespace().next()?;
    if single_command && plain_prefix_word(first) {
        if let Some(after_first) = part
            .strip_prefix(first)
            .and_then(|rest| rest.strip_prefix(' '))
        {
            if let Some(second) = after_first.split_whitespace().next() {
                if plain_prefix_word(second)
                    && after_first
                        .strip_prefix(second)
                        .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
                {
                    return Some(Rule {
                        tool: "Bash".to_owned(),
                        content: Some(format!("{first} {second} *")),
                    });
                }
            }
        }
    }
    Some(Rule {
        tool: "Bash".to_owned(),
        content: Some(format!("{first} *")),
    })
}

/// The text of the system message that announces working directories added to the Session, as
/// the comparator's next request carries it after the tool_result
/// (fixtures/authorization/bash-repeat-approval-120x40.json, the path case).
pub fn directories_added(dirs: &[PathBuf]) -> String {
    let mut text = "# Environment update\n - Additional working directories added:".to_owned();
    for dir in dirs {
        text.push_str(&format!("\n  - {}", dir.display()));
    }
    text
}

/// The folder a `/add-dir` path names, and what stops it being added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Folder {
    Missing(PathBuf),
    /// A file, not a folder.
    File(PathBuf),
    /// A working directory already: the project root (`root`) or one added to it.
    Working {
        path: PathBuf,
        root: bool,
    },
    /// A folder inside the working directory `working`: the project root (`root`) or one added
    /// to it.
    Within {
        path: PathBuf,
        working: PathBuf,
        root: bool,
    },
    /// A folder that can be added.
    New(PathBuf),
}

/// What a Session's calls are judged against: its policy and the places its paths resolve in.
/// The shell shows and changes it while a Turn runs (the /permissions panel and /add-dir), so the
/// Actions share it behind its own lock, which they hold only while they judge a call or resolve
/// a path, never while a Turn waits for a reply, an answer or an effect.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Judgement {
    agents: agent::Scope,
    /// The agent whose tools the shell is currently judging.
    pub active_agent: Option<String>,
    pub background_agents: bool,
    /// The list of agent types a request carries while it offers the Agent tool.
    agent_list: String,
    /// The tools the agent file of this sub-agent declares, in declared order: it has no other
    /// (fixtures/background/subagent-custom-print.json, request 2).
    agent_tools: Option<Vec<&'static str>>,
    agent_exclusions: Vec<&'static str>,
    task_tools: tasks::TaskTools,
    /// The Model at launch, for model-less inventory paths; requests use their own Model.
    launch_model: Option<String>,
    task_list: tasks::List,
    mcp_tools: Vec<mcp::Definition>,
    /// The server tools a list change added: ToolSearch finds them, while the deferred-tool list
    /// of every request and the tools offered without tool search stay as at start-up
    /// (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1]).
    mcp_added: std::collections::BTreeSet<&'static str>,
    /// The added server tools not announced yet, as when their Turn's Model had no tool search:
    /// none is callable until a Turn on a Model with tool search announces it.
    mcp_unannounced: std::collections::BTreeSet<&'static str>,
    pub(super) mcp_instructions: String,
    skills: Option<(Arc<Catalog>, String)>,
    pub mode_revision: u64,
    interactive: bool,
    pub policy: Policy,
    pub places: Places,
    /// How many additional working directories still precede the primary directory's grant.
    root_granted: Option<usize>,
    web_search: web_search::Service,
    pub(super) plan: plan::Plan,
    pub(super) discovery: tool_search::Discovery,
    /// Whether the shell the Bash tool runs is missing: a tool that needs it is then offered
    /// nowhere, ToolSearch's list of deferred tools included.
    shell_missing: bool,
}

/// A Session's [`Judgement`], shared by its Actions and the shell.
pub type SharedJudgement = Arc<Mutex<Judgement>>;

/// The judgement behind `shared`, locked. Each change to it is a single call, so a thread that
/// panicked while it held the lock left it whole.
pub fn judged(shared: &SharedJudgement) -> MutexGuard<'_, Judgement> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Judgement {
    pub fn plan_path(&self) -> Option<&Path> {
        self.plan.file()
    }

    pub fn shell_mode(&self) -> Mode {
        if self.plan.active {
            Mode::Plan
        } else {
            self.policy.mode
        }
    }

    /// A mode change outside plan approval needs an exit on the next request.
    pub fn cycle_by_key(&mut self, mode: Mode) {
        if self.plan.active {
            self.plan.exit_pending = true;
        }
        self.cycle_to(mode);
    }

    pub fn cycle_to(&mut self, mode: Mode) {
        self.mode_revision += 1;
        // The launch policy still holds Plan on first entry. Subsequent entries
        // come from the composer, even if the Session initially launched in plan.
        if mode == Mode::Plan && !self.plan.active {
            self.plan.cycled = self.policy.mode != Mode::Plan;
            self.plan.exit_pending = false;
        }
        self.plan.active = mode == Mode::Plan;
        self.policy.mode = if self.plan.active {
            Mode::Default
        } else {
            mode
        };
    }

    /// Does what an answer's offer says: saves its rule as a local one, adds its directory to the
    /// working directories, or switches to acceptEdits. Returns the grant the call then runs
    /// under, and the directory when it was new to the Session's added directories: the primary
    /// working directory the first time it is granted, without adding it twice
    /// (fixtures/authorization/grant-update-request-120x40.json, ADR 0048).
    pub fn accept(&mut self, offer: &Offer) -> (Grant, Option<PathBuf>) {
        match offer {
            Offer::Rule(rule) => {
                self.policy.allow(rule.clone(), Source::Local);
                (Grant::Rule(Source::Local), None)
            }
            Offer::Directory(dir) | Offer::SessionFolder(dir) => {
                let primary = self
                    .places
                    .root()
                    .is_some_and(|root| permission::same_path(root, dir));
                let added = match primary {
                    true => {
                        let new = self.root_granted.is_none();
                        let additional = self.places.additional().len();
                        self.root_granted.get_or_insert(additional);
                        new
                    }
                    false => self.places.add(dir.clone()),
                };
                (Grant::Rule(Source::Session), added.then(|| dir.clone()))
            }
            Offer::AcceptEdits | Offer::AcceptEditsFromPlan => {
                // Unmeasured order. Follow the measured mode-key and resumed-launch exits.
                self.cycle_by_key(Mode::AcceptEdits);
                (Grant::Mode, None)
            }
            Offer::AcceptEditsIn(dir) => {
                self.cycle_by_key(Mode::AcceptEdits);
                (
                    Grant::Mode,
                    self.places.add(dir.clone()).then(|| dir.clone()),
                )
            }
            Offer::ReadFolder(dir) => {
                self.policy
                    .allow(permission::read_folder_rule(dir), Source::Session);
                (Grant::Rule(Source::Session), None)
            }
            Offer::Nothing => (Grant::Rule(Source::Session), None),
        }
    }

    /// Removes an additional directory, keeping the remaining grants in their original order.
    pub(super) fn remove_directory(&mut self, folder: &Path) -> bool {
        let Some(removed) = self.places.remove(folder) else {
            return false;
        };
        if let Some(at) = self.root_granted.filter(|&at| removed < at) {
            self.root_granted = Some(at - 1);
        }
        true
    }

    fn disabled(&self, name: &str) -> bool {
        self.disabled_for(name, "", None)
    }

    pub(super) fn mcp_server(&self, name: &str) -> Option<McpServer<'static>> {
        if !name.starts_with("mcp__") {
            return None;
        }
        self.mcp_tools
            .iter()
            .find(|tool| tool.spec.name == name)
            .map(|tool| tool.server)
    }

    fn enabled_mcp<'a>(&'a self, model: &'a str) -> impl Iterator<Item = ToolSpec> + 'a {
        self.mcp_tools
            .iter()
            .filter(move |tool| !self.disabled_for(tool.spec.name, model, Some(tool.server)))
            .map(|tool| tool.spec)
    }

    fn withheld_by_agent(&self, name: &str) -> bool {
        (self.agent_tools.as_ref()).is_some_and(|tools| !tools.contains(&name))
            || self.agent_exclusions.contains(&name)
    }

    fn disabled_for(&self, name: &str, model: &str, server: Option<McpServer<'_>>) -> bool {
        let model = match model.is_empty() {
            true => self.launch_model.as_deref().unwrap_or(""),
            false => model,
        };
        self.withheld_by_agent(name)
            || (name == agent::SPEC.name && self.agents != agent::Scope::Main)
            || (tasks::is_task(name) && !tasks::enabled_for(self.task_tools, model))
            || ((name == question::SPEC.name
                || name == plan::SPEC.name
                || name == plan::ENTER.name)
                && !self.interactive)
            || (name == "Skill" && self.skills.is_none())
            || (name == "WebSearch" && self.web_search == web_search::Service::Off)
            // Monitor is print mode's main conversation's alone, and a deny rule for the whole
            // Bash tool takes it away too (chunk-x81e5t9f.js, `bmt=[_s`), as a missing shell
            // does: it is deferred, so that the search for deferred tools must not find it.
            || (name == monitor::SPEC.name
                && (self.interactive
                    || matches!(self.agents, agent::Scope::Child(_))
                    || self.shell_missing
                    || self.policy.disables("Bash", None)))
            || self.policy.disables(name, server)
    }

    pub fn set_skills(&mut self, mut catalog: Catalog) -> &Catalog {
        let listing = catalog.skill_listing();
        if let Some((previous, _)) = &self.skills {
            catalog.add_discovered(previous.discovered().to_vec());
        }
        &self.skills.insert((Arc::new(catalog), listing)).0
    }

    pub(super) fn append_listings(&self, environment: &mut String, announcement: Option<&str>) {
        let agents = (self.places.root().is_some() && !self.disabled(agent::SPEC.name))
            .then_some(self.agent_list.as_str());
        for text in [self.skill_listing(), agents, announcement]
            .into_iter()
            .flatten()
        {
            environment.push_str("\n\n");
            environment.push_str(text);
        }
    }

    pub(super) fn skill_listing(&self) -> Option<&str> {
        self.skills
            .as_ref()
            .map(|(_, listing)| listing.as_str())
            .filter(|text| !text.is_empty() && !self.disabled("Skill"))
    }

    /// The built-in tools an init record lists, independent of a request's Model: every enabled
    /// built-in, deferred ones in full, and ToolSearch when discovery is available.
    pub fn listed(&self, shell: bool) -> Vec<ToolSpec> {
        if self.places.root().is_none() {
            return Vec::new();
        }
        let searching = !self.pool().is_empty();
        let mut tools = TOOLS
            .into_iter()
            .filter(|tool| tool.name != "ToolSearch" || searching)
            .filter(|tool| !self.disabled(tool.name))
            .filter(|tool| !needs_shell(tool.name) || shell)
            .collect::<Vec<_>>();
        tools.sort_by_key(|tool| tool.name);
        tools
    }

    /// Current definitions without a request's Model. Discovery keeps unloaded schemas out of the
    /// list while the existing permission checks still govern every call. With tool search
    /// off, server tools follow the built-in tools in server configuration order
    /// (measurement n99, evidence 1d956e57).
    pub fn offered(&self, shell: bool) -> Vec<ToolSpec> {
        self.offered_for(shell, "")
    }

    /// The definitions a request to `model` offers. A Model without tool search gets the same
    /// list as with tool search switched off: no ToolSearch, nothing deferred, and server tools
    /// after the built-in tools in server configuration order.
    pub fn offered_for(&self, shell: bool, model: &str) -> Vec<ToolSpec> {
        if self.places.root().is_none() {
            return Vec::new();
        }
        let searching = self.searching(model);
        let mut tools = TOOLS
            .into_iter()
            .filter(|tool| tool.name != "ToolSearch" || searching)
            .filter(|tool| {
                !searching || !deferred(tool.name) || self.discovery.loaded.contains(tool.name)
            })
            .filter(|tool| !self.disabled_for(tool.name, model, None))
            .filter(|tool| !needs_shell(tool.name) || shell)
            .collect::<Vec<_>>();
        if self.background_agents {
            if let Some(agent) = tools.iter_mut().find(|tool| tool.name == agent::SPEC.name) {
                *agent = agent::SHELL;
            }
        }
        tools.sort_by_key(|tool| tool.name);
        if searching {
            tools.extend(
                self.enabled_mcp(model)
                    .filter(|t| self.discovery.loaded.contains(t.name)),
            );
            tools.sort_by_key(|tool| tool.name);
        } else {
            // A tool a list change added is not offered without tool search: unrecorded, this
            // keeps the definitions the Model has.
            tools.extend(
                self.enabled_mcp(model)
                    .filter(|tool| !self.mcp_added.contains(tool.name)),
            );
        }
        if let Some(declared) = &self.agent_tools {
            tools.sort_by_key(|tool| declared.iter().position(|name| *name == tool.name));
        }
        tools
    }

    /// Adds the server tools a list change brought, and returns the announcement of those
    /// ToolSearch finds for `model`, the Model of the running Turn: an added system-role message
    /// naming only the new tools
    /// (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json
    /// cases[1].expect.providerRequests). A tool it does not announce is announced later
    /// ([`Judgement::announce_added`]).
    fn add_mcp_tools(&mut self, specs: Vec<mcp::Definition>, model: &str) -> Option<String> {
        self.mcp_added
            .extend(specs.iter().map(|tool| tool.spec.name));
        self.mcp_unannounced
            .extend(specs.iter().map(|tool| tool.spec.name));
        self.mcp_tools.extend(specs);
        self.announce_added(model)
    }

    /// The announcement, in the recorded form, of the added server tools not announced yet that
    /// ToolSearch finds for `model`, the Model of the running Turn; from then they are callable.
    /// None when the Model has no tool search or finds none of them: no empty announcement.
    pub(super) fn announce_added(&mut self, model: &str) -> Option<String> {
        if self.mcp_unannounced.is_empty() || !self.searching(model) {
            return None;
        }
        let found = self
            .pool_for(model)
            .into_iter()
            .map(|tool| tool.name)
            .filter(|name| self.mcp_unannounced.contains(name))
            .collect::<Vec<_>>();
        if found.is_empty() {
            return None;
        }
        for name in &found {
            self.mcp_unannounced.remove(name);
        }
        Some(format!(
            "{}{}",
            tool_search::NOW_AVAILABLE,
            found.join("\n")
        ))
    }
}

/// What `/add-dir` makes of `entry` in `places`: the folder it names, from the project root, or
/// `~` or `~/` from the home directory, and whether it can be added. `~\` stays relative, and a
/// bare tilde names home (both measured on 2026-12-14, ticket 41). `exists` and `is_dir` tell
/// what is on disk (fixtures/settings/add-dir-120x40-and-print.json, errors; a folder already
/// added, or inside a working directory, by static reading of the comparator's bundle,
/// chunk-3q0hzbrw.js).
pub fn folder(
    places: &Places,
    entry: &str,
    exists: impl Fn(&Path) -> bool,
    is_dir: impl Fn(&Path) -> bool,
) -> Folder {
    let path = places.directory(entry);
    let root = |dir: &Path| places.root() == Some(dir);
    if let Some(working) = places
        .working
        .iter()
        .find(|dir| permission::same_path(dir, &path))
    {
        return Folder::Working {
            root: root(working),
            path,
        };
    }
    if !exists(&path) {
        return Folder::Missing(path);
    }
    if !is_dir(&path) {
        return Folder::File(path);
    }
    match places.holding(&path) {
        Some(working) => Folder::Within {
            root: root(working),
            working: working.to_path_buf(),
            path,
        },
        None => Folder::New(path),
    }
}

/// What the Session last saw of each file it read or changed. A Read replaces the earlier
/// state, and so does a Write or an Edit that was made (static reading of the comparator's
/// bundle, chunk-951pchen.js and chunk-apeq4vjx.js).
#[derive(Clone, Default)]
struct Reads(Vec<(PathBuf, ReadFile)>);

/// The state kept for one file: a hash of all its bytes as they were then, also after a Read
/// of a range of lines, so that a change outside the range is noticed; and whether the Model's
/// context holds the whole file as it was then. No hash for a file only marked as read.
#[derive(Clone, Default)]
struct ReadFile {
    hash: Option<u64>,
    in_context: bool,
}

impl Reads {
    /// The state kept for `path`, ignoring case as Windows does.
    fn get(&self, path: &Path) -> Option<&ReadFile> {
        self.0
            .iter()
            .find(|(known, _)| permission::same_path(known, path))
            .map(|(_, file)| file)
    }

    /// The state kept for `path`, an empty one when there was none.
    fn push(&mut self, path: impl AsRef<Path>) -> &mut ReadFile {
        let path = path.as_ref();
        let known = |(known, _): &(PathBuf, ReadFile)| permission::same_path(known, path);
        let at = match self.0.iter().position(known) {
            Some(at) => at,
            None => {
                self.0.push((path.to_path_buf(), ReadFile::default()));
                self.0.len() - 1
            }
        };
        &mut self.0[at].1
    }

    /// Keeps `bytes` as what the Session last saw of the file at `path`.
    fn remember(&mut self, path: &Path, bytes: &[u8], in_context: bool) {
        *self.push(path) = ReadFile {
            hash: Some(content_hash(bytes)),
            in_context,
        };
    }

    /// Whether the file at `path`, which holds `bytes` now, differs from what the Session last
    /// saw of it. The comparator looks at the modification time first and at the content only
    /// after a whole Read (static reading, chunk-apeq4vjx.js); Ryuzi compares the content alone.
    fn changed(&self, path: &Path, bytes: &[u8]) -> bool {
        self.get(path)
            .and_then(|file| file.hash)
            .is_some_and(|hash| hash != content_hash(bytes))
    }
}

/// A hash of a file's bytes, kept in place of the bytes to tell whether they changed.
fn content_hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

type ExpandSkill = fn(&Command, &str) -> Result<SkillPrompt, SkillError>;
type FindSkills = fn(&Path, &Path) -> Vec<(PathBuf, Vec<Command>)>;

/// The Actions of a Session: the judgement calls are judged against, the effects they may have,
/// the files read or written so far, the change the last checked Write or Edit proposed, with
/// its call's ID, what a read attaches, how long a command may run, whether the shell is
/// interactive, the Session's ID and the folder long outputs are saved in, and the background
/// commands still running.
pub struct Actions<E: Effects> {
    pub agents: agent::Runner,
    mcp: Option<Box<dyn mcp::Mcp>>,
    #[cfg(any(test, feature = "testing"))]
    pub steps: Option<std::sync::mpsc::Sender<(ToolStep, std::sync::mpsc::Sender<()>)>>,
    judgement: SharedJudgement,
    expand_skill: Option<ExpandSkill>,
    find_skills: Option<FindSkills>,
    /// Instructions checked for this call only, held back until approval.
    skill_body: Option<String>,
    /// The last check refused a dangerous removal, which the journal records as a safety check.
    dangerous_removal: bool,
    /// The last check refused a hook's allow for a sensitive path or a link that leaves the
    /// working directories, which the journal records as a safety check.
    safety_check: bool,
    /// The last check asks about a Monitor call only because a rule asks before the whole Bash
    /// tool runs: Bash's own decision would have let its command run.
    asks_as_bash: bool,
    effects: E,
    read: Reads,
    proposed: Option<(String, Change)>,
    attachments: Option<Box<dyn Attachments + Send>>,
    tool_results: Option<PathBuf>,
    timeouts: Timeouts,
    plan_profile: Option<PathBuf>,
    session: Option<(String, PathBuf)>,
    tasks: Vec<Started>,
    /// The notifications of background commands whose ends were taken up before they could be
    /// delivered ([`Actions::take_up_ends`]), in the order they ended.
    taken: std::collections::VecDeque<Notification>,
    /// The ends taken up outside the interactive shell that [`Actions::ended_now`] has not given
    /// yet, wherever they were taken up, in the order they ended.
    untold: Vec<Notification>,
}

#[cfg(any(test, feature = "testing"))]
#[derive(Debug, PartialEq)]
pub enum ToolStep {
    Ready,
    Bash,
    Returned,
    Question,
    Handoff,
    End,
    Running,
    Recorded,
    Answered,
}

#[cfg(any(test, feature = "testing"))]
impl Cancel {
    pub fn pause_step(&self, step: ToolStep) {
        if let Some(steps) = &self.steps {
            let (resume, held) = std::sync::mpsc::channel();
            if steps.send((step, resume)).is_ok() {
                held.recv_timeout(Duration::from_secs(10)).unwrap();
            }
        }
    }
}

pub fn is_web_tool(name: &str) -> bool {
    matches!(name, "WebFetch" | "WebSearch")
}

/// What the call that started the background command `began` gives besides its result text, in
/// the journal and in print mode's stream: a Bash call the command's object, a Monitor call the
/// monitor's. An Agent call that launched a sub-agent gives, in the stream alone, the launch's
/// object, with the ID `model` of the Model the Turn's requests go to.
pub fn start_record(call: &ToolUse, began: &Background, model: &str) -> Value {
    let task = &began.task;
    if let Some(launched) = &began.launched {
        return agent::launch_record(task, &began.shell.description, model, &launched.prompt);
    }
    match monitor::input(&call.input) {
        Ok(input) if call.name == monitor::SPEC.name => monitor::record(&task.id, input.timeout_ms),
        _ => bash::background_record(&task.id, &task.file, &began.shell.command),
    }
}

/// Whether the tool `name` runs a command in the shell, and is offered only where one is.
fn needs_shell(name: &str) -> bool {
    name == "Bash" || name == monitor::SPEC.name
}

fn deferred(name: &str) -> bool {
    name == "NotebookEdit"
        || tasks::is_task(name)
        || name == bash::STOP.name
        || name == monitor::SPEC.name
        || name == plan::SPEC.name
        || name == plan::ENTER.name
        || is_web_tool(name)
        || name.starts_with("mcp__")
}

/// The first input member `call` carries that its tool's schema in [`TOOLS`] does not name, for
/// the tool whose refusal of an unexpected parameter is recorded: Grep (`-c` beside output_mode
/// content, fixtures/context/grep-context-and-aliases-print.json, grep-alias-pairs). Other tools
/// have no recorded refusal and are not checked; NotebookEdit keeps its general text by the
/// notebook recording's identity note.
fn unexpected_parameter(call: &ToolUse) -> Option<String> {
    if call.name != "Grep" {
        return None;
    }
    let tool = TOOLS.iter().find(|tool| tool.name == call.name)?;
    let Ok(Value::Object(schema)) = serde_json::from_str::<Value>(tool.schema) else {
        return None;
    };
    let Some(Value::Object(properties)) = schema.get("properties") else {
        return None;
    };
    call.input
        .keys()
        .find(|key| !properties.contains_key(key.as_str()))
        .cloned()
}

/// The edit a NotebookEdit call asks for, or none for an input the comparator's schema refuses:
/// notebook_path and new_source must be strings, cell_id a string when given, cell_type 'code' or
/// 'markdown', edit_mode 'replace', 'insert' or 'delete', and no other member is taken
/// (fixtures/authorization/notebook-edit-more-print.json, expected.schema).
fn notebook_edit(call: &ToolUse) -> Option<notebook::Edit<'_>> {
    const MEMBERS: [&str; 5] = [
        "notebook_path",
        "cell_id",
        "new_source",
        "cell_type",
        "edit_mode",
    ];
    let input = &call.input;
    if input.keys().any(|key| !MEMBERS.contains(&key.as_str())) {
        return None;
    }
    let optional = |key| match input.get(key) {
        None => Some(None),
        Some(value) => value.as_str().map(Some),
    };
    call.file_path()?;
    let operation = match optional("edit_mode")? {
        None | Some("replace") => Operation::Replace,
        Some("insert") => Operation::Insert,
        Some("delete") => Operation::Delete,
        Some(_) => return None,
    };
    let cell_type = optional("cell_type")?;
    if !matches!(cell_type, None | Some("code" | "markdown")) {
        return None;
    }
    Some(notebook::Edit {
        operation,
        cell_id: optional("cell_id")?.unwrap_or_default(),
        cell_type,
        new_source: call.text("new_source")?,
    })
}

/// A background command's end: its notice, the prompt it sends when no Turn runs, the summary
/// that names the command and how it ended, its exit code, the command with the background
/// commands still running after it, and whether a sub-agent started it. A monitor's event and
/// its stop by Ryuzi are told the same way, and `told` says which this is. So is the end of a
/// sub-agent launched in the background, with 1 as the code of one that failed: `ended` names
/// it as such ([`Background::launched`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    pub told: Told,
    pub notice: String,
    pub prompt: String,
    pub summary: String,
    pub code: i32,
    pub ended: Background,
    pub agent: bool,
}

/// What a [`Notification`] tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// A background command ended by itself.
    Ended,
    /// A monitor that still runs sent an event.
    Event,
    /// Ryuzi stopped a monitor, at its timeout or for too much output: the notice of that is
    /// its last event.
    Expired,
}

/// A background command the Actions started: its task, the call that started it and that call's
/// description, whether a sub-agent started it, and the watch of a monitor.
#[derive(Debug, Clone)]
struct Started {
    task: Task,
    call: String,
    shell: RunningShell,
    agent: bool,
    watch: Option<monitor::Shared>,
}

/// How a command came to run in the background: a Bash call asked for it, the user moved a
/// running command there, or a Monitor call started it with this timeout in milliseconds and
/// this watch.
enum Start {
    Asked,
    Moved,
    Monitor(f64, monitor::Shared),
}

/// A background command that started, that a TaskStop call ended or that ended by itself: its
/// task, the call that started it, what it runs, and the background tasks still running after
/// the change ([`Actions::running_tasks`]). A sub-agent launched in the background is told the
/// same way, with what a command does not have in `launched`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Background {
    pub task: Task,
    pub call: String,
    pub shell: RunningShell,
    pub running: Vec<RunningShell>,
    pub launched: Option<agent::Launched>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningShell {
    pub id: String,
    pub description: String,
    pub command: String,
    pub started: Instant,
}

/// The longest folder a prompt's folder choice names; a longer one gives the command's rule
/// instead (fixtures/authorization/prompt-choice-wrap-120x40-80x24.json, lengthRules.folderCap).
const FOLDER_CHOICE_CAP: usize = 160;

impl<E: Effects> Actions<E> {
    pub fn new(policy: Policy, places: Places, effects: E) -> Actions<E> {
        let shell_missing = !effects.has_shell();
        Actions {
            agents: agent::Runner::default(),
            #[cfg(any(test, feature = "testing"))]
            steps: None,
            judgement: Arc::new(Mutex::new(Judgement {
                agents: agent::Scope::Disabled,
                active_agent: None,
                background_agents: false,
                agent_list: String::new(),
                agent_tools: None,
                agent_exclusions: Vec::new(),
                task_tools: Default::default(),
                launch_model: None,
                task_list: Default::default(),
                mcp_tools: Vec::new(),
                mcp_added: Default::default(),
                mcp_unannounced: Default::default(),
                mcp_instructions: String::new(),
                skills: None,
                interactive: false,
                policy,
                places,
                root_granted: None,
                mode_revision: 0,
                web_search: web_search::Service::default(),
                plan: Default::default(),
                discovery: Default::default(),
                shell_missing,
            })),
            effects,
            mcp: None,
            expand_skill: None,
            find_skills: None,
            skill_body: None,
            dangerous_removal: false,
            safety_check: false,
            asks_as_bash: false,
            read: Reads::default(),
            proposed: None,
            attachments: None,
            tool_results: None,
            timeouts: Timeouts::default(),
            plan_profile: None,
            session: None,
            tasks: Vec::new(),
            taken: Default::default(),
            untold: Vec::new(),
        }
    }

    pub fn with_skills(mut self, catalog: Catalog, expand: ExpandSkill, find: FindSkills) -> Self {
        self.judged().set_skills(catalog);
        self.expand_skill = Some(expand);
        self.find_skills = Some(find);
        self
    }

    pub fn with_tool_search(self, var: impl Fn(&str) -> Option<String>) -> Self {
        self.judged().discovery.disabled = var("ENABLE_TOOL_SEARCH").as_deref() == Some("false");
        self
    }

    pub fn set_task_tools(&self, model: Option<&str>, var: impl Fn(&str) -> Option<String>) {
        let mut judged = self.judged();
        judged.task_tools = tasks::switches(var);
        judged.launch_model = model.filter(|model| !model.is_empty()).map(str::to_owned);
    }

    /// A non-planning launch closes any planning instructions still in history.
    pub fn reopen_tools(&self, reopened: &crate::domain::journal::Reopened) {
        self.restore_tools(&reopened.records);
        let mut judged = self.judged();
        judged.task_list = tasks::List::from_saved(reopened.tasks.clone());
        judged.plan.exit_pending =
            judged.shell_mode() != Mode::Plan && plan::reminders(&reopened.history).count > 0;
    }

    pub fn restore_tools(&self, records: &[crate::domain::journal::Record]) {
        use crate::domain::journal::Record;
        if let Some(profile) = &self.plan_profile {
            self.restore_plan(profile, records);
        }
        let no_response = Message::AssistantBlocks(Vec::new());
        let messages = records.iter().filter_map(|record| match record {
            Record::Message(message) | Record::Prompt { message, .. } => Some((message, &[][..])),
            Record::InvalidResultFlags { message, indices } => Some((message, indices.as_slice())),
            Record::NoResponse => Some((&no_response, &[][..])),
            _ => None,
        });
        let mut judged = self.judged();
        let pool = judged.pool();
        judged.discovery.restore(messages, &pool);
    }

    pub fn restore_messages<'a>(&self, messages: impl Iterator<Item = &'a Message>) {
        let mut judged = self.judged();
        let pool = judged.pool();
        judged
            .discovery
            .restore(messages.map(|m| (m, &[][..])), &pool);
    }

    pub fn with_web_search(self, service: web_search::Service) -> Self {
        self.judged().web_search = service;
        self
    }

    /// Runs commands with `timeouts`.
    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Actions<E> {
        self.timeouts = timeouts;
        self
    }

    /// Words a background command's result for the interactive shell, and leaves the end of one
    /// during a Turn to the shell ([`Actions::notification`]) instead of the Turn.
    pub fn interactive(self) -> Actions<E> {
        self.judged().interactive = true;
        self
    }

    /// Runs calls for Session `id`, saving a command's long output in `results`.
    pub fn set_session(&mut self, id: &str, results: PathBuf) {
        self.session = Some((id.to_owned(), results));
    }

    /// The folders the running Session saves its tools' long outputs in, which Read, Grep and
    /// Glob may read without the outside question: the commands' and the fetches' folders, each
    /// only when it is `{sessionId}/tool-results` for the Session's own identifier. A sub-agent
    /// runs on its parent's Actions, so its rounds save in and read this same folder. An
    /// identifier holding a separator or naming `.` or `..` has none.
    fn own_results(&self) -> Vec<PathBuf> {
        let Some((id, folder)) = &self.session else {
            return Vec::new();
        };
        if id.is_empty() || id == "." || id == ".." || id.contains(['/', '\\']) {
            return Vec::new();
        }
        let own = |dir: &&PathBuf| {
            dir.file_name() == Some("tool-results".as_ref())
                && dir.parent().and_then(Path::file_name) == Some(id.as_ref())
        };
        let mut folders: Vec<PathBuf> = [Some(folder), self.tool_results.as_ref()]
            .into_iter()
            .flatten()
            .filter(own)
            .cloned()
            .collect();
        folders.dedup();
        folders
    }

    /// Ends the Session's part of the Actions. A notification still queued
    /// ([`Actions::take_up_ends`]) belongs to the Session left, whose output files go here: it
    /// is dropped, never delivered into the next one.
    pub fn leave_session(&mut self) {
        self.agents.active.clear();
        self.taken.clear();
        self.untold.clear();
        if let Some((id, _)) = self.session.take() {
            self.effects.remove_task_output(&id);
        }
    }

    /// Whether a background command the Actions started is still running, or ended with its
    /// notification still to deliver ([`Actions::take_up_ends`]).
    pub fn running(&self) -> bool {
        !self.tasks.is_empty() || !self.taken.is_empty() || !self.agents.active.is_empty()
    }

    pub fn shell_count(&self) -> usize {
        self.tasks.len()
    }

    pub fn shells(&self) -> impl DoubleEndedIterator<Item = &RunningShell> {
        self.tasks.iter().map(|task| &task.shell)
    }

    /// The background tasks that run, in the order they started: the commands, and the
    /// sub-agents launched in the background that have not run yet.
    fn running_tasks(&self) -> Vec<RunningShell> {
        let agents = self.agents.queued.iter().map(agent::Queued::shell);
        let mut running: Vec<RunningShell> = self.shells().cloned().chain(agents).collect();
        running.sort_by_key(|task| task.started);
        running
    }

    /// Whether a sub-agent launched in the background ended and the Turn its notification
    /// starts is still to run.
    pub fn awaits_agent_turn(&self) -> bool {
        (self.taken.iter()).any(|notification| notification.ended.launched.is_some())
    }

    /// Read the same file supplied in the Bash result. Bound the preview even
    /// when a command produces one very long line or keeps writing during a read.
    pub fn shell_output(&mut self, id: &str, lines: usize) -> Option<Vec<String>> {
        use std::io::Read;
        const PREVIEW: u64 = 64 * 1024;
        let task = self.tasks.iter().find(|task| task.task.id == id)?;
        let (size, mut file) = self.effects.open_read(&task.task.file).ok()?;
        let skip = size.saturating_sub(PREVIEW);
        if skip > 0 {
            io::copy(&mut file.by_ref().take(skip), &mut io::sink()).ok()?;
        }
        let bytes = read::load(file.take(size - skip), size - skip, PREVIEW).ok()?;
        let mut tail: Vec<_> = String::from_utf8_lossy(&bytes)
            .lines()
            .rev()
            .take(lines)
            .map(str::to_owned)
            .collect();
        tail.reverse();
        Some(tail)
    }

    pub fn stop_shell(&mut self, id: &str) -> bool {
        let Some(at) = self.tasks.iter().position(|task| task.task.id == id) else {
            return false;
        };
        if !self.effects.stop_task(id) {
            return false;
        }
        // The writer's eventual exit event no longer starts a notification Turn.
        self.tasks.remove(at);
        true
    }

    /// The background command `id` names that a TaskStop call may reach: one the main
    /// conversation of this Session started and still holds, looked up by the ID its Bash result
    /// gave. A sub-agent's command is not reached, and a sub-agent's call reaches none.
    fn stoppable(&self, id: &str) -> Option<&Started> {
        if matches!(self.judged().agents, agent::Scope::Child(_)) {
            return None;
        }
        self.tasks
            .iter()
            .find(|started| started.task.id == id && !started.agent)
    }

    /// Runs the TaskStop `call`, allowed under `grant`: ends the command it names through the
    /// shell's own stop ([`Actions::stop_shell`]), so that its end sends no notification. A
    /// command that is not [`Actions::stoppable`], or that ended before the stop reached it, is
    /// left as it is and the call gets the error that no task has its ID.
    fn run_stop(
        &mut self,
        call: &ToolUse,
        grant: Grant,
    ) -> (ToolResult, Report, Option<Background>) {
        let id = bash::stop_target(&call.input).unwrap_or_default();
        let not_found = || {
            let text = format!("<tool_use_error>{}</tool_use_error>", bash::no_task(id));
            (ToolResult::not_run(&call.id, text), Report::Refused, None)
        };
        if let Some(mut task) = self.agents.stop(id) {
            task.running = self.running_tasks();
            let report = Report::Ran {
                grant,
                shell: None,
                change: None,
            };
            let text = serde_json::json!({
                "message": format!("Successfully stopped task: {id} ({})", task.shell.description),
                "task_id": id,
                "task_type": "local_agent",
            })
            .to_string();
            return (ToolResult::ran(&call.id, text, None), report, Some(task));
        }
        let Some(started) = self.stoppable(id).cloned() else {
            return not_found();
        };
        if !self.stop_shell(id) {
            return not_found();
        }
        let text = bash::stopped(id, &started.shell.command);
        let stopped = Background {
            task: started.task,
            call: started.call,
            shell: started.shell,
            running: self.running_tasks(),
            launched: None,
        };
        let report = Report::Ran {
            grant,
            shell: None,
            change: None,
        };
        (ToolResult::ran(&call.id, text, None), report, Some(stopped))
    }

    /// Agent completions already waiting together form a single shell Turn.
    /// Do not cross a command notification or wait for an unfinished agent.
    pub fn notification_batch(&mut self) -> Vec<Notification> {
        let Some(first) = self.notification(None) else {
            return Vec::new();
        };
        let mut batch = vec![first];
        if batch[0].ended.launched.is_some() {
            while let Some(next) = self.taken.pop_front_if(|n| n.ended.launched.is_some()) {
                batch.push(next);
            }
        }
        batch
    }

    /// The notification of a background command that ended: the prompt its end sends, and its
    /// summary. With `stop`, waits for one while any runs, until `stop` says the wait is over, as
    /// print mode's Ctrl+C does: then none is returned, and the commands still running end with
    /// the Actions. The ends taken up already ([`Actions::take_up_ends`]) come first.
    pub fn notification(&mut self, stop: Option<&dyn Fn() -> bool>) -> Option<Notification> {
        let stopped = || stop.is_some_and(|stop| stop());
        loop {
            if stopped() {
                return None;
            }
            if let Some(taken) = self.taken.pop_front() {
                return Some(taken);
            }
            if self.watch(Instant::now()) {
                continue;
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
            // The interrupt reaches the console's background commands too, which may end
            // before the wait sees it.
            if stopped() {
                self.tasks.remove(at);
                return None;
            }
            // A monitor's end comes after the events that were still due, and carries the lines
            // that waited when its command ended; its notice holds its summary as an event's
            // holds its description (fixtures/background/bg-monitor-print.json).
            let (summary, shown, event) = match self.tasks[at].watch.take() {
                Some(watch) => {
                    let end = monitor::locked(&watch).end(Instant::now());
                    for event in &end.events {
                        let event = self.event(at, event, Told::Event, None);
                        self.taken.push_back(event);
                    }
                    let description = &self.tasks[at].shell.description;
                    let summary = monitor::end_summary(description, code, end.wrote);
                    let body = end.body.map(|body| monitor::escape(&body));
                    let shown = monitor::escape(&summary);
                    (summary, shown, body)
                }
                None => {
                    let summary = bash::summary(&self.tasks[at].shell.description, code);
                    (summary.clone(), summary, None)
                }
            };
            let started = self.tasks.remove(at);
            let event: Vec<String> = (event.iter())
                .map(|event| format!("<event>{event}</event>"))
                .collect();
            let notice = bash::notice(
                bash::NOTICE,
                &started.task.id,
                &started.call,
                &started.task.file,
                bash::status(code),
                &shown,
                &event,
            );
            let prompt = bash::notification(&notice);
            let ended = Background {
                task: started.task,
                call: started.call,
                shell: started.shell,
                running: self.running_tasks(),
                launched: None,
            };
            self.taken.push_back(Notification {
                told: Told::Ended,
                notice,
                prompt,
                summary,
                code,
                ended,
                agent: started.agent,
            });
            return self.taken.pop_front();
        }
    }

    /// Looks at the monitors at `now`: queues the events due by then for
    /// [`Actions::notification`] to give, and stops a monitor whose timeout is reached, or that
    /// left events out for too long, through the shell's own stop, as a TaskStop call does: the
    /// lines that wait and the notice of the stop are its last events, and its end sends nothing
    /// more. The shell that keeps a monitor's command stops it at that moment by itself, also
    /// while a request is out or a call runs; the stop here then only takes that up. A monitor
    /// whose command ended before the stop reached it is left to that end. Whether anything was
    /// queued.
    fn watch(&mut self, now: Instant) -> bool {
        let queued = self.taken.len();
        let mut at = 0;
        while at < self.tasks.len() {
            let Some(watch) = self.tasks[at].watch.clone() else {
                at += 1;
                continue;
            };
            let id = self.tasks[at].task.id.clone();
            let file = self.tasks[at].task.file.clone();
            // The watch is not held while the shell stops the command: the threads that copy
            // what the command wrote tell the watch, and the stop waits for them.
            let stop = monitor::locked(&watch).look(now);
            if stop && self.effects.stop_task(&id) {
                monitor::locked(&watch).stopped(&file);
            }
            let (events, last) = monitor::locked(&watch).told();
            for event in &events {
                let event = self.event(at, event, Told::Event, None);
                self.taken.push_back(event);
            }
            match last {
                Some(text) => {
                    let mut stopped = self.event(at, &text, Told::Expired, Some(&file));
                    self.tasks.remove(at);
                    stopped.ended.running = self.running_tasks();
                    self.taken.push_back(stopped);
                }
                None => at += 1,
            }
        }
        self.taken.len() > queued
    }

    /// The notification of the event `text` of the monitor at `at` among the background
    /// commands, which is held as running: the event's notice, with the path `exact` as it is
    /// written, and the description as the summary a stop's records give.
    fn event(&self, at: usize, text: &str, told: Told, exact: Option<&Path>) -> Notification {
        let started = &self.tasks[at];
        let summary = monitor::event_summary(&started.shell.description);
        let event = monitor::body(text, exact);
        let notice = bash::event_notice(&started.task.id, &summary, &event);
        Notification {
            told,
            prompt: bash::notification(&notice),
            notice,
            summary: started.shell.description.clone(),
            code: 0,
            ended: Background {
                task: started.task.clone(),
                call: started.call.clone(),
                shell: started.shell.clone(),
                running: self.running_tasks(),
                launched: None,
            },
            agent: started.agent,
        }
    }

    /// Whether the Turn that runs on these Actions is the main conversation's outside the
    /// interactive shell: the one that takes up background commands' ends as they come.
    fn takes_up_ends(&self) -> bool {
        let judged = self.judged();
        !judged.interactive && !matches!(judged.agents, agent::Scope::Child(_))
    }

    /// The notifications of the background commands whose ends were taken up while a Turn runs
    /// ([`Actions::ended_now`] just before), in the order they ended, whose notices the Turn's
    /// next request carries (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa, o19). The interactive
    /// shell gets none: it notifies once the Turn has ended (interactive.json,
    /// narrowed.interactiveNotificationTurn). The end of a sub-agent launched in the background
    /// is never among them: it stays for the wait after the Turn, where it is the prompt of a
    /// Turn of its own, also while another notification's Turn runs.
    fn ended_within_turn(&mut self) -> Vec<Notification> {
        if !self.takes_up_ends() {
            return Vec::new();
        }
        let (kept, within): (Vec<_>, Vec<_>) =
            (self.taken.drain(..)).partition(|notification| notification.ended.launched.is_some());
        self.taken.extend(kept);
        within
    }

    /// Takes up the ends of the background commands that ended by now, as the Turn does between
    /// its steps ([`Actions::take_up_ends`]), and gives the notifications of every end taken up
    /// since the last call, wherever it was taken up (TaskStop's lookup takes some up too), each
    /// once; they are still delivered where any is. The interactive shell and a sub-agent's Turn
    /// take up none here, and a sub-agent's Turn leaves what was taken up to the main one.
    pub fn ended_now(&mut self) -> Vec<Notification> {
        if !self.takes_up_ends() {
            return Vec::new();
        }
        self.take_up_ends();
        std::mem::take(&mut self.untold)
    }

    /// The background command the main conversation's Bash call `call` started, or the
    /// sub-agent its Agent call `call` launched in the background, as print mode reports a
    /// start; none for another call, or one a sub-agent made.
    fn began(&self, call: &str) -> Option<Background> {
        if !self.takes_up_ends() {
            return None;
        }
        if let Some(launched) = self.agents.began(call, self.running_tasks()) {
            return Some(launched);
        }
        let started = self.tasks.iter().find(|started| started.call == call)?;
        (!started.agent).then(|| Background {
            task: started.task.clone(),
            call: started.call.clone(),
            shell: started.shell.clone(),
            running: self.running_tasks(),
            launched: None,
        })
    }

    /// Takes up the ends of the background commands that already ended, as the Turn does between
    /// its steps ([`Actions::ended_now`]), so that none is held as running any more. Their
    /// notifications are kept, in order, for [`Actions::notification`] to deliver where it
    /// delivers any: the Turn's next request, or the notification Turn once the Turn has ended;
    /// outside the interactive shell they are also kept for [`Actions::ended_now`] to give.
    pub fn take_up_ends(&mut self) {
        let mut taken = std::mem::take(&mut self.taken);
        let ended: Vec<Notification> = std::iter::from_fn(|| self.notification(None)).collect();
        if !self.judged().interactive {
            // A monitor's event ends nothing: it is delivered, and no end is told for it.
            let ends = ended.iter().filter(|ended| ended.told != Told::Event);
            self.untold.extend(ends.cloned());
        }
        taken.extend(ended);
        self.taken = taken;
    }

    /// The policy and places calls are judged against, shared with whoever shows or changes them
    /// while a Turn runs.
    pub fn judgement(&self) -> SharedJudgement {
        self.judgement.clone()
    }

    fn judged(&self) -> MutexGuard<'_, Judgement> {
        let mut child = judged(&self.judgement);
        if let Some(live) = &self.agents.live {
            // Keep discovery and file restrictions local. Refresh the session
            // state on every check, including a recheck after a hook or prompt.
            let session = judged(live);
            child.policy.clone_from(&session.policy);
            child.places.clone_from(&session.places);
            child.mode_revision = session.mode_revision;
            child.root_granted = session.root_granted;
            child.plan.clone_from(&session.plan);
        }
        child
    }

    /// Attaches what `attachments` finds after each read that runs.
    pub fn attach_with(&mut self, attachments: Box<dyn Attachments + Send>) {
        self.attachments = Some(attachments);
    }

    pub fn keep_tool_results_in(&mut self, folder: Option<PathBuf>) {
        self.tool_results = folder;
    }

    #[cfg(test)]
    pub fn grant_directory(&mut self, directory: PathBuf) -> bool {
        judged(&self.judgement).places.add(directory)
    }

    /// Replace grants in place so the policy editor and tool inventory see the
    /// same launch settings as the next Turn.
    pub fn restore_permissions(
        &mut self,
        policy: Policy,
        places: Places,
        service: web_search::Service,
    ) {
        self.proposed = None;
        let mut judged = self.judged();
        judged.policy = policy;
        judged.places = places;
        judged.web_search = service;
        judged.root_granted = None;
        judged.plan = Default::default();
    }

    /// Compaction removes the Model's view while preserving the evidence
    /// used by the read and change checks (clearForCompaction).
    pub fn compact_reads(&mut self) {
        for (_, file) in &mut self.read.0 {
            file.in_context = false;
        }
    }

    /// Drops the read state that belonged to the previous Session. Its grants stay, as the
    /// comparator keeps them through /clear: the mode, the Session's allow rules and every
    /// working directory added at launch, by a prompt's choice or by /add-dir (measured on the
    /// pinned 2.1.337 on 2026-12-14; ticket 34's comment of that day).
    pub fn clear_session(&mut self) {
        // Unmeasured: /clear starts a new Session with no loaded definitions.
        self.judged().discovery.clear();
        self.judged().task_list = Default::default();
        self.judged().plan.clear();
        if let Some((catalog, _)) = &mut self.judged().skills {
            Arc::make_mut(catalog).clear_discovered();
        }
        self.read = Reads::default();
        if let Some(attachments) = &mut self.attachments {
            attachments.clear_session();
        }
    }

    /// The additional working directories the environment message of a new Session names:
    /// those of the places and, once an answer granted the primary one, that one too, where the
    /// grant put it. The comparator lists it there after /clear (the same measurement).
    pub fn advertised(&self) -> Vec<PathBuf> {
        let judged = self.judged();
        let mut additional = judged.places.additional().to_vec();
        if let (Some(at), Some(root)) = (judged.root_granted, judged.places.root()) {
            additional.insert(at.min(additional.len()), root.to_path_buf());
        }
        additional
    }

    /// The files the read `call` that ran attaches, each with its text.
    fn after_read(&mut self, call: &ToolUse) -> Vec<(PathBuf, String)> {
        let Some(path) = call.text("file_path") else {
            return Vec::new();
        };
        let path = self.judged().places.resolve(Path::new(path));
        match &mut self.attachments {
            Some(attachments) => attachments.after_read(&path),
            None => Vec::new(),
        }
    }

    fn discover_skills(&self, call: &ToolUse, announcements: &mut Vec<Message>) {
        let (Some(find), Some(path)) = (self.find_skills, call.text("file_path")) else {
            return;
        };
        let places = self.places();
        let Some(root) = places.root() else {
            return;
        };
        if self.judged().disabled("Skill") {
            return;
        }
        for (folder, skills) in find(root, &places.resolve(Path::new(path))) {
            let mut judged = self.judged();
            let (catalog, _) = judged.skills.as_mut().expect("Skill offered");
            let added = Arc::make_mut(catalog).add_discovered(skills);
            let folder = folder.display().to_string();
            let slash = folder.replace(std::path::MAIN_SEPARATOR, "/");
            let mut lines = String::new();
            for skill in added {
                if skill.file.as_ref().is_some_and(|f| f.model_invocable) {
                    lines.push_str(&format!(
                        "\n- {}: {} ({slash}/)",
                        skill.name, skill.description
                    ));
                }
            }
            if !lines.is_empty() {
                announcements.push(Message::System(format!(
                    "Skills were found in {folder} after a file beside it was read. They can be \
                     loaded with the Skill tool like the ones listed before.\n{lines}"
                )));
            }
        }
    }

    /// `path` as the transcript names it: relative to the working directory when it is inside
    /// it.
    fn shown(&self, path: &Path) -> String {
        let judged = self.judged();
        judged
            .places
            .root()
            .and_then(|root| path.strip_prefix(root).ok())
            .unwrap_or(path)
            .display()
            .to_string()
    }

    /// Whether `path` was read, or written, in this Session, ignoring case as Windows does.
    fn was_read(&self, path: &Path) -> bool {
        self.read.get(path).is_some()
    }

    /// Whether a Write or an Edit of the existing file at `path` must be refused with
    /// [`NOT_READ`]. Write always requires a prior Read for an existing notebook. Otherwise,
    /// where Read needs no permission prompt, the file can be changed unread
    /// (fixtures/authorization/write-over-and-edit-failures-print.json,
    /// unread.txt in acceptEdits; edit-write-remaining-print.json, the unread Edit); where it may
    /// not, the change is refused (add-dir-120x40-and-print.json, an Edit outside the working
    /// directories in acceptEdits). Static reading of the comparator's bundle, chunk-apeq4vjx.js,
    /// gives the rule for both tools; evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc measured it
    /// outside any fixture for a Write and an Edit outside the working directories in the default
    /// mode, acceptEdits and bypassPermissions, and under a Read ask rule in acceptEdits.
    fn unread_refused(&self, tool: &str, path: &Path) -> bool {
        if self.was_read(path) {
            return false;
        }
        // Write cannot skip Read for a notebook, even with Read permission. Seeing its
        // cells counts here even though Edit lacks the full JSON in context.
        if tool == "Write"
            && Path::new(path.to_string_lossy().trim_end_matches(['.', ' ']))
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ipynb"))
        {
            return true;
        }
        !self.can_read(path)
    }

    fn can_read(&self, path: &Path) -> bool {
        // Release the lock before resolving paths through the effects.
        let judged = self.judged().clone();
        matches!(self.file_read(&judged, path, &[]), Decision::Allow(_))
    }

    /// The bytes of the file at `path`, none when there is no file there or it cannot be read.
    fn bytes(&mut self, path: &Path) -> Option<Vec<u8>> {
        match self.effects.exists(path) {
            true => self.effects.read(path).ok(),
            false => None,
        }
    }

    /// The change the Write or Edit `call` proposes to the file at `path`, read only once
    /// [`Actions::check`] found no deny rule for it. A Write over an existing file the Session
    /// never read is refused with [`NOT_READ`] for notebooks or if Read would ask. An Edit's input
    /// checks look at the file, each refused with the comparator's text: old_string equal to
    /// new_string, before the file is read; a file that does not exist, with the Read tool's text
    /// (fixtures/context/read-tool-results-print.json), unless old_string is empty, which makes
    /// the file; an empty old_string over a file that holds more than whitespace (these two
    /// measured outside any fixture, evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4); a file the
    /// Session never read and may not read without asking, as for a Write. A change since Read
    /// takes precedence over a missing or ambiguous old_string (see [`CHANGED_SINCE_READ`]).
    /// Otherwise the Edit reports the missing string or the match count. None for an Edit of a
    /// file that exists but cannot be read, whose run then fails. NotebookEdit always needs a
    /// prior Read and checks for a change before parsing or looking up the cell
    /// (fixtures/authorization/notebook-edit-print.json, expected.rule); before those it checks
    /// the path's extension and that an insert names a cell type, and a file gone since its Read
    /// fails as the comparator's check of its time does
    /// (fixtures/authorization/notebook-edit-more-print.json, expected.inputChecks).
    fn propose(&mut self, call: &ToolUse, path: &Path) -> Result<Option<Change>, String> {
        let change = |before, after| Change {
            path: path.to_path_buf(),
            before,
            after,
            cell: None,
        };
        if call.name == "NotebookEdit" {
            let edit = notebook_edit(call).ok_or("Invalid notebook edit")?;
            if path
                .extension()
                .is_none_or(|extension| extension != "ipynb")
            {
                return Err(NOT_A_NOTEBOOK_PATH.into());
            }
            if edit.operation == Operation::Insert && edit.cell_type.is_none() {
                return Err("Cell type is required when using edit_mode=insert.".into());
            }
            if !self.was_read(path) {
                return Err(NOT_READ.into());
            }
            let bytes = self
                .effects
                .read(path)
                .map_err(|error| match error.kind() {
                    io::ErrorKind::NotFound => format!(
                    "Error calling tool (NotebookEdit): ENOENT: no such file or directory, stat \
                     '{}'",
                    path.display()
                ),
                    _ => error.to_string(),
                })?;
            if self.read.changed(path, &bytes) {
                return Err(CHANGED_SINCE_READ.into());
            }
            let mut id = String::new();
            if edit.operation == Operation::Insert {
                use ring::rand::{SecureRandom, SystemRandom};
                let mut random = [0; 4];
                SystemRandom::new()
                    .fill(&mut random)
                    .map_err(|_| "Cannot generate cell ID")?;
                id = format!("{:08x}", u32::from_be_bytes(random));
            }
            let (after, cell) = notebook::edit(&bytes, &edit, &id)?;
            return Ok(Some(Change {
                cell: Some(Box::new(cell)),
                ..change(Some(bytes), after)
            }));
        }
        if call.name == "Write" {
            if self.effects.exists(path) && self.unread_refused(&call.name, path) {
                return Err(NOT_READ.into());
            }
            let before = self.bytes(path);
            if before
                .as_deref()
                .is_some_and(|bytes| self.read.changed(path, bytes))
            {
                return Err(CHANGED_SINCE_READ.into());
            }
            let content = call.text("content").unwrap_or_default();
            return Ok(Some(change(before, content.as_bytes().to_vec())));
        }
        if unchanged(call) {
            return Err(NO_CHANGE.into());
        }
        let old = call.text("old_string").unwrap_or_default();
        let new = call.text("new_string").unwrap_or_default();
        if !self.effects.exists(path) {
            return match old.is_empty() {
                true => Ok(Some(change(None, new.as_bytes().to_vec()))),
                false => Err(format!("{MISSING_FILE} {}.", self.cwd().display())),
            };
        }
        check_edit_path(path, old)?;
        // The edit works on the file's bytes, so that bytes that are not UTF-8 elsewhere in it
        // are kept as they are.
        let Ok(bytes) = self.effects.read(path) else {
            return Ok(None);
        };
        let text = EditText::of(&bytes);
        if old.is_empty() {
            return match String::from_utf8_lossy(&bytes).trim().is_empty() {
                true => Ok(Some(change(
                    Some(bytes),
                    text.saved(new.as_bytes().to_vec()),
                ))),
                false => Err("Cannot create new file - file already exists.".into()),
            };
        }
        if self.unread_refused(&call.name, path) {
            return Err(NOT_READ.into());
        }
        let all = call
            .input
            .get("replace_all")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let count = text.occurrences(old);
        // Recovery requires an unambiguous match (or replace_all) and permission to read
        // without asking (static reading of the comparator's bundle, chunk-apeq4vjx.js).
        let applies = count == 1 || (all && count > 1);
        if self.read.changed(path, &bytes) && (!applies || !self.can_read(path)) {
            return Err(CHANGED_SINCE_READ.into());
        }
        if !applies {
            return Err(match count {
                0 => format!("String to replace not found in file.\nString: {old}"),
                many => many_matches(many, old),
            });
        }
        Ok(Some(change(Some(bytes), text.replaced(old, new))))
    }

    /// What running the Write or Edit `call` makes of the file at `path`: the change its check
    /// proposed, or one proposed now (an input check's text when it fails), as it stands against
    /// the file now, as the comparator applies it (the clearance stale-and-unknown.json,
    /// evidence ff0687ae-07e4-4d0a-95fc-ca48abef8fc2). A Write is judged against the Session's
    /// read of its file, not against its proposal: one whose file the Session read and which no
    /// longer holds the bytes its change was proposed from writes nothing (case stale-write); one
    /// whose file the Session never read writes its content over what the file holds now, its
    /// rows the diff against that (evidence d9f504d6-edd5-4b44-b7e2-e21ae4159e55 and
    /// 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case stale-write-new: the file was made while the
    /// Create prompt was open), unless it may not
    /// read that file without asking (static reading). An Edit whose file changed is made again
    /// on what the file holds now: where its old_string is gone nothing is written, and where it
    /// is still there the edit is made, its result noting, for a file the Session read, that the
    /// file holds other changes. Where it is there more than once without replace_all nothing is
    /// written: a file the Session never read fails with the input check's text (evidence
    /// d9f504d6-edd5-4b44-b7e2-e21ae4159e55, case stale-edit-many), one it read with the stale
    /// text (static reading of the comparator's bundle, chunk-apeq4vjx.js). An Edit that makes a
    /// new file carries the note that its state is current, as a Write does (evidence
    /// 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4, case create-acceptedits). An Edit of a file that
    /// exists but cannot be read fails with the read's error.
    fn change_for(&mut self, call: &ToolUse, path: &Path) -> Result<Applying, String> {
        let proposed = match self.proposed.take() {
            Some((id, change)) if id == call.id => {
                if call.name == "Edit" {
                    check_edit_path(path, call.text("old_string").unwrap_or_default())?;
                }
                Some(change)
            }
            _ => match self.propose(call, path) {
                // The notebook check that comes after the permission check fails with its text
                // as it is (fixtures/authorization/notebook-edit-more-print.json,
                // attachments-and-removed-file).
                Err(text) if notebook::after_permission(&text) => return Ok(Applying::Stale(text)),
                proposed => proposed?,
            },
        };
        let Some(change) = proposed else {
            let error = self.effects.read(path).err();
            return Err(error.map_or_else(|| STALE.to_owned(), |error| error.to_string()));
        };
        let now = self.bytes(path);
        if now == change.before {
            let note = match now {
                _ if change.cell.is_some() => "",
                None => CURRENT,
                Some(_) if call.name == "Write" => CURRENT,
                Some(bytes) if self.read.changed(path, &bytes) => MODIFIED,
                Some(_) if self.read.get(path).is_some_and(|file| file.in_context) => CURRENT,
                Some(_) => "",
            };
            return Ok(Applying::Make(change, note));
        }
        if change.cell.is_some() {
            return Err(CHANGED_SINCE_READ.into());
        }
        let read = self.was_read(path);
        if call.name == "Write" {
            return match (read, now) {
                (true, _) => Ok(Applying::Stale(STALE.to_owned())),
                (false, Some(_)) if self.unread_refused(&call.name, path) => Err(NOT_READ.into()),
                (false, now) => Ok(Applying::Make(
                    Change {
                        before: now,
                        ..change
                    },
                    CURRENT,
                )),
            };
        }
        let Some(now) = now else {
            return Ok(Applying::Stale(STALE.to_owned()));
        };
        let old = call.text("old_string").unwrap_or_default();
        let new = call.text("new_string").unwrap_or_default();
        let all = call.input.get("replace_all").and_then(Value::as_bool) == Some(true);
        let text = EditText::of(&now);
        match text.occurrences(old) {
            count if count == 1 || (count > 1 && all) => {
                let after = text.replaced(old, new);
                let change = Change {
                    path: path.to_path_buf(),
                    before: Some(now),
                    after,
                    cell: None,
                };
                Ok(Applying::Make(change, if read { MODIFIED } else { "" }))
            }
            _ if read => Ok(Applying::Stale(STALE.to_owned())),
            0 => Ok(Applying::Stale(NOT_APPLIED.to_owned())),
            many => Ok(Applying::Stale(many_matches(many, old))),
        }
    }

    /// The question a call that needs approval for `ask` is put with: what its prompt's second
    /// choice offers, and the `change` it previews. A command that changes a path, in a working
    /// directory or outside them all, offers the path when it is a folder and otherwise the folder
    /// that holds it (fixtures/authorization/bash-repeat-approval-120x40.json,
    /// grant-outside-and-repeat-120x40.json); a folder longer than [`FOLDER_CHOICE_CAP`]
    /// characters gives the rule for the command's first word instead, which allows the command
    /// in the working directories only. A `cp` or `mv` with an option gets that rule too, which
    /// does not stop the next one from asking (comparator run of 2026-12-14, ticket 34's second
    /// comment of that date: "2. Yes, and don’t ask again for: cp *" for
    /// `cp --target-directory=.. a.txt`, saved and asked again). A file change outside them
    /// is offered acceptEdits with its folder, or in acceptEdits its folder alone.
    fn question(
        &self,
        judged: &Judgement,
        call: &ToolUse,
        ask: Ask,
        change: Option<Change>,
    ) -> Question {
        let folder = |path: &PathBuf| match self.effects.is_dir(path) {
            true => path.clone(),
            false => path
                .parent()
                .map_or_else(|| path.clone(), Path::to_path_buf),
        };
        let reading = matches!(call.name.as_str(), "Read" | "Glob" | "Grep");
        let offer = match (&ask, call.name.as_str()) {
            (Ask::SuspiciousPath(path), _) => Offer::Directory(folder(path)),
            // bash-shapes-follow-ups-120x40.json, d-plain-default-tty.
            (Ask::Command(part), "Bash")
                if judged.policy.mode == Mode::Default
                    && call.text("command") == Some(part.as_str())
                    && permission::mkdir_output(part).is_some() =>
            {
                judged
                    .places
                    .root()
                    .map_or(Offer::Nothing, |root| Offer::Directory(root.to_owned()))
            }
            (Ask::ShellPath { path, command, .. } | Ask::ShellOutside { path, command, .. }, _) => {
                let folder = folder(path);
                match folder.display().to_string().chars().count() > FOLDER_CHOICE_CAP {
                    true => lasting_rule(command, false).map_or(Offer::Nothing, Offer::Rule),
                    false => Offer::Directory(folder),
                }
            }
            (Ask::Command(part), _) => {
                let single = call.text("command").is_some_and(|raw| {
                    raw.trim() == part && permission::split_command(raw).len() == 1
                });
                lasting_rule(part, single).map_or(Offer::Nothing, Offer::Rule)
            }
            (Ask::ShellFlags(part), _) => {
                lasting_rule(part, false).map_or(Offer::Nothing, Offer::Rule)
            }
            (Ask::Read(path), _) => Offer::ReadFolder(folder(path)),
            (Ask::Skill { .. }, _) => Offer::Rule(Rule {
                tool: call.name.clone(),
                content: call.text("skill").map(str::to_owned),
            }),
            (Ask::ToolSearch { rule, .. }, _) => Offer::Rule(rule.clone()),
            (Ask::Mcp, _) => Offer::Rule(Rule {
                tool: call.name.clone(),
                content: None,
            }),
            (Ask::WebSearch(_), _) => Offer::Rule(Rule {
                tool: call.name.clone(),
                content: None,
            }),
            (Ask::WebFetch { host, .. }, _) => Offer::Rule(Rule {
                tool: call.name.clone(),
                content: Some(format!("domain:{host}")),
            }),
            // In acceptEdits, a read an ask rule matches asks with Yes and No only
            // (webfetch-read-ask-prompt-120x40.json, readAskRulePrompt.afterAcceptEdits).
            (Ask::Rule, _) if reading && judged.policy.mode == Mode::AcceptEdits => Offer::Nothing,
            (Ask::Rule, _) if reading => Offer::AcceptEdits,
            // In acceptEdits only the folder is offered (fixtures/settings/
            // add-dir-120x40-and-print.json, writeOutsideAddedDir).
            (Ask::Edit(path), "Write" | "Edit" | "NotebookEdit")
                if judged.places.holding(path).is_none() =>
            {
                match judged.policy.mode {
                    Mode::AcceptEdits => Offer::SessionFolder(folder(path)),
                    _ => Offer::AcceptEditsIn(folder(path)),
                }
            }
            // plan-mode-questions-120x40: only the cycled workspace prompt omits choice 2.
            (Ask::Edit(_), "Write" | "Edit") if judged.plan.active => {
                if judged.plan.cycled {
                    Offer::Nothing
                } else {
                    Offer::AcceptEditsFromPlan
                }
            }
            (_, "Write" | "Edit" | "NotebookEdit") => Offer::AcceptEdits,
            _ => Offer::Nothing,
        };
        Question {
            mode_revision: judged.mode_revision,
            ask,
            offer,
            change,
        }
    }

    /// The text a Monitor call that needs approval for `ask` gets where nobody can be asked:
    /// the usual one, naming the tool whose rule asked, for a rule; the comparator's own where
    /// only the rule that asks before the whole Bash tool runs keeps a command from running
    /// that Bash's decision lets run, and for a command no rule allows; and otherwise what the
    /// Bash tool gives.
    fn monitor_unanswered(&self, ask: &Ask) -> String {
        let judged = self.judged();
        let asks = |tool: &str| {
            let mut rules = judged.policy.rules(permission::Kind::Ask).iter();
            rules.any(|(rule, _)| rule.covers(tool, None, permission::Kind::Ask))
        };
        match ask {
            Ask::Rule if asks(monitor::SPEC.name) => unanswered_text(monitor::SPEC.name, ask),
            Ask::Rule if self.asks_as_bash => monitor::ASKS_AS_BASH.to_owned(),
            Ask::Command(part) if !permission::command_substitution(part) => {
                monitor::NEEDS_APPROVAL.to_owned()
            }
            ask => unanswered_text("Bash", ask),
        }
    }

    pub fn mode(&self) -> Mode {
        self.judged().shell_mode()
    }

    #[cfg(test)]
    fn set_mode(&mut self, mode: Mode) {
        self.judged().policy.mode = mode;
    }

    /// ADR 0041: ordinary interactive calls in plan mode use default permission checks.
    pub fn set_shell_mode(&mut self, mode: Mode) {
        self.judged().cycle_to(mode);
    }

    /// The places calls are judged against now.
    pub fn places(&self) -> Places {
        self.judged().places.clone()
    }

    /// Whether the effects have a shell to run Bash in.
    pub fn has_shell(&self) -> bool {
        self.effects.has_shell()
    }

    /// The definitions offered for this Session now.
    pub fn offered(&self) -> Vec<ToolSpec> {
        let shell = self.effects.has_shell();
        self.judged().offered(shell)
    }

    /// The active catalog, including skills discovered since launch.
    pub fn skill_catalog(&self) -> Option<Arc<Catalog>> {
        self.judged()
            .skills
            .as_ref()
            .map(|(catalog, _)| catalog.clone())
    }

    /// The built-in tools an init record lists, independent of any request's Model.
    pub fn listed(&self) -> Vec<ToolSpec> {
        let shell = self.effects.has_shell();
        self.judged().listed(shell)
    }

    pub fn available(&self, name: &str) -> bool {
        let judged = self.judged();
        self.available_in(name, &judged, "")
    }

    fn callable(&self, name: &str, judged: &Judgement, model: &str) -> bool {
        !judged.agents.omits(name) && self.available_in(name, judged, model)
    }

    fn available_in(&self, name: &str, judged: &Judgement, model: &str) -> bool {
        let server = judged.mcp_server(name);
        judged.places.root().is_some()
            && (server.is_some() || TOOLS.iter().any(|tool| tool.name == name))
            && !judged.disabled_for(name, model, server)
            // A server tool a list change added is given to the Model only through tool search
            // ([`Judgement::offered_for`]): without it, it is as unknown as any other name. Until
            // it has been announced, it is unknown with tool search too.
            && (!judged.mcp_added.contains(name)
                || (judged.searching(model) && !judged.mcp_unannounced.contains(name)))
            && (name != "ToolSearch" || !judged.pool_for(model).is_empty())
            && (!needs_shell(name) || self.effects.has_shell())
    }

    /// The decision for `call` before any effect. A Write or an Edit reads its file to propose
    /// its change, which its input checks look at first ([`Actions::propose`]): a call they refuse
    /// is refused before the ask and allow decision (fixtures/authorization/
    /// write-over-and-edit-failures-print.json, edit-write-remaining-print.json). Its deny rules
    /// come before the file is read, after only the check that an Edit changes something, so that
    /// a denied file is neither read nor described by the checks' texts
    /// (fixtures/settings/permission-rule-forms-print.json; the deny rules before the file's
    /// checks and the Read rule's refusal measured outside any fixture in the default mode and
    /// bypassPermissions, evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4; the no-change check
    /// before the deny rules by static reading of the comparator's bundle, chunk-apeq4vjx.js).
    #[cfg(any(test, feature = "testing"))]
    pub fn check(&mut self, call: &ToolUse) -> Check {
        self.check_for(call, "")
    }

    fn check_for(&mut self, call: &ToolUse, model: &str) -> Check {
        self.check_with_rule_for(call, false, model)
    }

    #[cfg(test)]
    fn check_with_rule(&mut self, call: &ToolUse, one_call: bool) -> Check {
        self.check_with_rule_for(call, one_call, "")
    }

    fn check_with_rule_for(&mut self, call: &ToolUse, one_call: bool, model: &str) -> Check {
        let snapshot = self.judged().clone();
        self.check_snapshot(call, one_call, snapshot, model)
    }

    fn allow_one_call(
        &self,
        judged: &mut Judgement,
        call: &ToolUse,
        path: Option<&Path>,
    ) -> Result<(), permission::HookBlock> {
        use permission::HookBlock::Ordinary;
        let places = &judged.places;
        match (call.name.as_str(), path) {
            ("Bash", _) => {
                return judged.policy.allow_hook_shell(
                    call.text("command").ok_or(Ordinary)?,
                    places,
                    self.effects.shell_home(),
                    |p, d| self.effects.bash_path(p, d),
                );
            }
            ("Read" | "Write" | "Edit" | "NotebookEdit", Some(path)) => {
                let resolved = self.effects.bash_path(path, false).ok_or(Ordinary)?;
                let roots = places.hook_roots(|p, d| self.effects.bash_path(p, d))?;
                if places.holding(path).is_some() != roots.holding(&resolved).is_some() {
                    return Err(Ordinary);
                }
                let write = call.name == "Write" && path == resolved;
                places.hook_target(path, write)?;
                places.hook_target(&resolved, write)?;
            }
            ("WebFetch" | "WebSearch", _) => {}
            (name, _) if name.starts_with("mcp__") => {}
            _ => return Err(Ordinary),
        }
        judged.policy.allow(
            Rule {
                tool: call.name.clone(),
                content: None,
            },
            Source::Session,
        );
        Ok(())
    }

    /// The decision for `call` under its PreToolUse hooks' `verdict`, judged on the snapshot
    /// `judged`. Where somebody can be asked, a hook's ask gives this one call a whole-tool ask
    /// rule of the Session, so that the usual evaluator forms the question, also over an allow
    /// rule (fixtures/extensions/pretooluse-ask-with-allow-rule-120x40.json). A Glob or a Grep
    /// is judged by the rules that name Read, so its rule names Read, and its question is the
    /// one about reading where it searches.
    fn check_hooked(
        &mut self,
        call: &mut ToolUse,
        verdict: &Verdict,
        mut judged: Judgement,
        model: &str,
    ) -> (Check, Meta) {
        let child = matches!(judged.agents, agent::Scope::Child(_));
        let interactive = judged.interactive;
        let asks = interactive && matches!(verdict, Verdict::Ask(_));
        let search = asks && matches!(call.name.as_str(), "Glob" | "Grep");
        if asks {
            let rule = Rule {
                tool: if search { "Read" } else { &call.name }.to_owned(),
                content: None,
            };
            judged.policy.ask(rule, Source::Session);
        }
        let (mut check, meta) =
            hooks::decide(call, Some(verdict), child, interactive, |call, allow| {
                self.check_snapshot(call, allow, judged, model)
            });
        if let (true, Check::Ask(question)) = (search, &mut check) {
            if question.ask == Ask::Rule {
                let (searched, _) = read_aliases(call);
                question.ask = Ask::Read(match call.name.as_str() {
                    "Glob" => self.glob_target(&searched).0,
                    _ => self.search_target(&searched),
                });
            }
        }
        (check, meta)
    }

    fn check_snapshot(
        &mut self,
        call: &ToolUse,
        one_call: bool,
        mut judged: Judgement,
        model: &str,
    ) -> Check {
        self.skill_body = None;
        self.dangerous_removal = false;
        self.safety_check = false;
        let name = call.name.as_str();
        if !self.callable(name, &judged, model) {
            // A tool that only the tools list of the sub-agent's agent file keeps out, Agent
            // included (fixtures/background/subagent-tools-print.json, thirdRequestToolResult).
            let withheld = judged.withheld_by_agent(name);
            judged.agent_tools = None;
            judged.agent_exclusions.clear();
            let undeclared =
                withheld && (name == agent::SPEC.name || self.available_in(name, &judged, model));
            // So is Monitor where only a deny rule for the whole Bash tool takes it away.
            let undeclared = undeclared
                || (name == monitor::SPEC.name
                    && !judged.agents.omits(name)
                    && !judged.interactive
                    && self.effects.has_shell()
                    && judged.policy.disables("Bash", None)
                    && !judged.policy.disables(name, None));
            let known = !judged.agents.omits(name)
                && TOOLS.iter().any(|tool| tool.name == name)
                && (name != monitor::SPEC.name || !judged.interactive)
                && (name != agent::SPEC.name || !judged.interactive)
                && (name != plan::SPEC.name || judged.interactive)
                && (name != plan::ENTER.name || judged.interactive)
                && !(name == "ToolSearch" && judged.discovery.disabled);
            let text = match known {
                _ if undeclared => format!(
                    "<tool_use_error>Error: No such tool available: {name}. {name} is not among \
                     the tools available here. Continue with the tools you have.</tool_use_error>"
                ),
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
        let refused = |text: String| {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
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
        let (aliased, _) = read_aliases(call);
        let call = &aliased;
        // No recording pins an unexpected parameter against Grep's other input errors; it is
        // refused with them, before any permission decision (fixtures/context/
        // grep-context-and-aliases-print.json, grep-alias-pairs).
        if let Some(parameter) = unexpected_parameter(call) {
            return refused(format!(
                "InputValidationError: {name} failed due to the following issue:\nAn \
                 unexpected parameter `{parameter}` was provided"
            ));
        }
        if name == "NotebookEdit" && notebook_edit(call).is_none() {
            return invalid();
        }
        // TaskStop checks its input and looks its task up before its permission decision, so an
        // ID that names no task is refused without a question and lists no denial
        // (fixtures/background/bg-unknown-stop-print.json). A command that has ended is no task
        // even before the Turn takes its end up (bk-stop-ended-print.json); an end taken up here
        // is told before the call's result, as any other ([`Actions::ended_now`]).
        if name == bash::STOP.name {
            let id = match bash::stop_target(&call.input) {
                Ok(id) => id,
                Err(Some(text)) => return refused(text.into()),
                Err(None) => return invalid(),
            };
            self.take_up_ends();
            if self.stoppable(id).is_none() && !self.agents.active().any(|a| a.task.id == id) {
                return refused(bash::no_task(id));
            }
        }
        let denied = |denial| {
            let result = ToolResult::not_run(&call.id, denial_text(name, &denial));
            match denial {
                Denial::Plan(_) | Denial::DontAsk => Check::ModeDenied(result),
                Denial::Redirection { source, .. } => {
                    Check::Refuse(result, Report::RedirectionDenied(source))
                }
                _ => Check::Refuse(result, Report::Denied),
            }
        };
        // Monitor checks its input, then asks where a rule asks before the whole Monitor tool
        // runs. Otherwise its decision is Bash's for its command, below, made with each allow
        // rule for the whole Monitor tool standing in the place of those for the whole Bash
        // tool, which do not let a monitor run. A rule that asks before the whole Bash tool runs
        // is set aside for that decision and asks afterwards, about a command the decision lets
        // run, also one Bash would run without a question, and about one no rule matches: a
        // deny rule that matches the command still refuses it, and a question a rule or a path
        // puts stays that question (chunk-pttehbb1.js, `He`:
        // `if(c===null||h.behavior==="deny")return h`, then only `h.behavior==="ask"` is
        // returned, and a command no rule matches is `behavior:"passthrough"` in
        // chunk-apeq4vjx.js; chunk-x81e5t9f.js, `Umo`).
        let mut watched = None;
        let mut bash_asks = false;
        self.asks_as_bash = false;
        if name == monitor::SPEC.name {
            match monitor::input(&call.input) {
                Ok(_) => {}
                Err(Some(text)) => return refused(text),
                Err(None) => return invalid(),
            }
            let whole = |kind, tool: &str| {
                let rules = judged.policy.rules(kind).iter();
                let whole: Vec<_> = rules
                    .filter(|(rule, _)| rule.covers(tool, None, kind))
                    .cloned()
                    .collect();
                whole
            };
            if !whole(permission::Kind::Ask, name).is_empty() {
                return match judged.policy.mode {
                    Mode::DontAsk => denied(Denial::DontAsk),
                    _ => Check::Ask(self.question(&judged, call, Ask::Rule, None)),
                };
            }
            let asking = whole(permission::Kind::Ask, "Bash");
            let own = whole(permission::Kind::Allow, name);
            let allowing = whole(permission::Kind::Allow, "Bash");
            bash_asks = !asking.is_empty();
            for (rule, source) in asking {
                judged.policy.remove(permission::Kind::Ask, &rule, source);
            }
            for (rule, source) in allowing {
                judged.policy.remove(permission::Kind::Allow, &rule, source);
            }
            for (_, source) in &own {
                let bash = Rule {
                    tool: "Bash".into(),
                    content: None,
                };
                judged.policy.add(permission::Kind::Allow, bash, *source);
            }
            watched = Some(own.first().map(|(_, source)| *source));
        }
        if name == "Skill" {
            let (Some(expand), Some(skill)) = (self.expand_skill, call.text("skill")) else {
                return invalid();
            };
            if call
                .input
                .iter()
                .any(|(k, v)| !matches!(k.as_str(), "skill" | "args") || !v.is_string())
            {
                return invalid();
            }
            // Deny before lookup or file I/O. Release the lock while reading the snapshot.
            let catalog = {
                if judged
                    .policy
                    .skill_rule(permission::Kind::Deny, skill)
                    .is_some()
                {
                    return denied(Denial::SkillRule);
                }
                judged.skills.as_ref().expect("Skill offered").0.clone()
            };
            let loaded = catalog.model_prompt(skill).and_then(|command| {
                expand(command, call.text("args").unwrap_or_default())
                    .map(|prompt| (command, prompt))
            });
            let (error, disabled) = match loaded {
                Ok((command, prompt)) => {
                    if one_call && !prompt.declares_tools {
                        judged.policy.allow(
                            Rule {
                                tool: name.into(),
                                content: Some(command.name.clone()),
                            },
                            Source::Session,
                        );
                    }
                    let decision = judged.policy.decide(
                        Call::Skill {
                            name: &command.name,
                            description: &command.description,
                            declares_tools: prompt.declares_tools,
                        },
                        &judged.places,
                    );
                    let check = match decision {
                        Decision::Deny(reason) => return denied(reason),
                        Decision::Allow(grant) => Check::Run(grant),
                        Decision::Ask(ask) => Check::Ask(self.question(&judged, call, ask, None)),
                    };
                    drop(judged);
                    self.skill_body = Some(prompt.body);
                    return check;
                }
                Err(SkillError::Unknown) => (format!("Unknown skill: {skill}"), false),
                Err(SkillError::Disabled) => (
                    format!(
                    "Skill {skill} cannot be used with Skill tool due to disable-model-invocation. \
                     Only the user can start it, by typing /{skill}. Say so, and do not carry out \
                     its steps in another way."
                ),
                    true,
                ),
            };
            return Check::RefuseSkill {
                result: ToolResult::not_run(
                    &call.id,
                    format!("<tool_use_error>{error}</tool_use_error>"),
                ),
                disabled,
            };
        }
        if let ("Bash", Some(command)) = (name, call.text("command")) {
            if command.contains(|c: char| c.is_control() && !matches!(c, '\t' | '\n')) {
                return refused(BASH_CONTROL_ERROR.into());
            }
            // A long first sleep is refused unless it runs in the background
            // (fixtures/authorization/bash-process-control-print.json).
            let background = call.input.get("run_in_background") == Some(&Value::Bool(true));
            if let Some(text) = bash::blocked(command).filter(|_| !background) {
                return refused(text);
            }
        }
        let path = call
            .file_path()
            .map(|path| judged.places.resolve(Path::new(path)));
        if name == question::SPEC.name {
            return match question::parse(call) {
                Err(Some(issue)) => refused(issue),
                Err(None) => invalid(),
                Ok(_) if judged.shell_mode() == Mode::DontAsk => denied(Denial::DontAsk),
                Ok(item) => Check::Collect(item),
            };
        }
        if name == plan::SPEC.name {
            if judged.shell_mode() != Mode::Plan {
                return refused(plan::NOT_IN_PLAN_MODE.into());
            }
            return Check::ApprovePlan(self.plan_approval(call, &judged));
        }
        // Only the person at the terminal can agree: no rule, hook answer or saved choice is
        // consulted, and the question offers none. In plan mode the call succeeds at once.
        if name == plan::ENTER.name {
            if matches!(judged.agents, agent::Scope::Child(_)) {
                return refused(plan::ONLY_MAIN.into());
            }
            if judged.shell_mode() == Mode::Plan {
                return Check::Run(Grant::Mode);
            }
            return Check::Ask(Question {
                mode_revision: judged.mode_revision,
                ask: Ask::Rule,
                offer: Offer::Nothing,
                change: None,
            });
        }
        let change = match (name, &path) {
            ("Write" | "Edit" | "NotebookEdit", Some(path)) => {
                if name == "Edit" && unchanged(call) {
                    return refused(NO_CHANGE.into());
                }
                // A notebook's deny rules come after its input checks, with the decision below
                // (fixtures/authorization/notebook-edit-more-print.json,
                // deny-edit-rule-after-input-checks).
                let denial = match name {
                    "NotebookEdit" => None,
                    _ => judged.policy.denies_change(name, path, &judged.places),
                };
                if let Some(denial) = denial {
                    return denied(denial);
                }
                match self.propose(call, path) {
                    Ok(change) => change,
                    // This check comes after the permission check, when the call runs.
                    Err(text) if notebook::after_permission(&text) => None,
                    Err(text) => return refused(text),
                }
            }
            _ => None,
        };
        self.proposed = change.clone().map(|change| (call.id.clone(), change));
        // Evaluate the same snapshot before adding a one-call rule. A matching
        // wildcard can otherwise hide a Workspace grant such as `echo $HOME`.
        let mut try_hook = one_call;
        // The one place a read of the Session's own saved tool results is let through.
        let own = self.own_results();
        let (decision, blocked) = loop {
            let decide = |call: Call| judged.policy.decide(call, &judged.places);
            let decision = match (name, call.text("command"), path.as_deref()) {
                ("Agent", ..) if agent::valid(call) => Decision::Allow(Grant::Mode),
                (name, ..) if tasks::is_task(name) && tasks::valid(call) => {
                    Decision::Allow(Grant::Mode)
                }
                (name, ..) if name.starts_with("mcp__") => match judged.mcp_server(name) {
                    Some(server) => decide(Call::Mcp { name, server }),
                    // The availability check above lets no such name through; a tool with no
                    // known server is never granted by a rule.
                    None => Decision::Ask(Ask::Mcp),
                },
                (name, ..) if name == bash::STOP.name => decide(Call::TaskStop),
                ("ToolSearch", ..) => {
                    if let Err(issue) = tool_search::query(call) {
                        return refused(issue);
                    }
                    decide(Call::ToolSearch)
                }
                ("Bash" | "Monitor", Some(command), _) => {
                    let decision = judged.policy.decide_with_paths(
                        Call::Bash(command),
                        &judged.places,
                        judged.shell_mode(),
                        |path, directory| self.effects.bash_path(path, directory),
                    );
                    if decision == Decision::Allow(Grant::Workspace)
                        && permission::echoes_home(command)
                        && self.effects.shell_home().is_some_and(|home| {
                            Some(home) != judged.places.home.as_deref().and_then(Path::to_str)
                        })
                    {
                        return Check::Ask(self.question(
                            &judged,
                            call,
                            Ask::Command(command.into()),
                            None,
                        ));
                    }
                    if decision == Decision::Allow(Grant::Mode)
                        && judged.policy.mode == Mode::AcceptEdits
                    {
                        if let Some((_, file)) = permission::mkdir_output(command) {
                            let path = judged.places.resolve(Path::new(file));
                            if !self.effects.missing_or_regular_file(&path) {
                                return Check::Ask(self.question(
                                    &judged,
                                    call,
                                    Ask::Command(command.into()),
                                    None,
                                ));
                            }
                        }
                    }
                    decision
                }
                ("Write" | "Edit" | "NotebookEdit", _, Some(path)) => {
                    match decide(Call::Edit { tool: name, path }) {
                        Decision::Ask(Ask::Edit(_))
                            if name != "NotebookEdit"
                                && self.plan_file(&judged.plan, path, true) =>
                        {
                            Decision::Allow(Grant::PlanFile)
                        }
                        decision => decision,
                    }
                }
                ("Read", _, Some(path)) => {
                    let decision = self.file_read(&judged, path, &own);
                    // validateInput honors a deny rule before rejecting a binary suffix.
                    // No other permission decision may turn this refusal into a question.
                    if decision != Decision::Deny(Denial::Path) {
                        if let Some(text) = read::binary_error(path) {
                            return Check::Refuse(
                                ToolResult::not_run(&call.id, text),
                                Report::Refused,
                            );
                        }
                    }
                    decision
                }
                ("WebSearch", ..) if web_search::Search::parse(call).is_some() => {
                    decide(Call::WebSearch)
                }
                ("WebFetch", ..) => {
                    let Some(fetch) = web_fetch::Fetch::parse(call) else {
                        return invalid();
                    };
                    decide(Call::WebFetch(fetch.host()))
                }
                ("Glob", ..) if call.text("pattern").is_some() => {
                    self.read_decision(&judged, &self.glob_target(call).0, &own)
                }
                ("Grep", ..) if call.text("pattern").is_some() => {
                    self.read_decision(&judged, &self.search_target(call), &own)
                }
                _ => return invalid(),
            };
            if !try_hook || !matches!(decision, Decision::Ask(_) | Decision::Deny(Denial::DontAsk))
            {
                break (decision, None);
            }
            try_hook = false;
            if let Err(block) = self.allow_one_call(&mut judged, call, path.as_deref()) {
                break (decision, Some(block));
            }
        };
        // A monitor that may run reports why: the mode that lets everything run, else the allow
        // rule for the whole Monitor tool, else that Bash's decision for its command let it
        // (the comparator's `subcommandResults`), which the Workspace grant stands for here.
        let decision = match (decision, watched) {
            (Decision::Allow(_), Some(_)) if bash_asks => {
                self.asks_as_bash = true;
                match judged.policy.mode {
                    Mode::DontAsk => Decision::Deny(Denial::DontAsk),
                    _ => Decision::Ask(Ask::Rule),
                }
            }
            (Decision::Ask(Ask::Command(part)), Some(_))
                if bash_asks && !permission::command_substitution(&part) =>
            {
                self.asks_as_bash = true;
                Decision::Ask(Ask::Rule)
            }
            (Decision::Allow(_), Some(rule)) => Decision::Allow(match rule {
                _ if judged.policy.mode == Mode::BypassPermissions => Grant::Mode,
                Some(source) => Grant::Rule(source),
                None => Grant::Workspace,
            }),
            (decision, _) => decision,
        };
        if !judged.interactive
            && matches!(name, "Bash" | "Write")
            && matches!(
                decision,
                Decision::Ask(
                    Ask::Edit(_)
                        | Ask::Command(_)
                        | Ask::ShellOutside { .. }
                        | Ask::ShellPath { .. }
                        | Ask::ShellFlags(_)
                        | Ask::ShellTraversal
                        | Ask::OutsidePipe(_)
                ) | Decision::Deny(Denial::DontAsk)
            )
        {
            // A settings path (HookBlock::Write) is recorded with two different decisions,
            // which this cause does not tell apart; it keeps its plain record.
            self.safety_check = matches!(
                blocked,
                Some(permission::HookBlock::Sensitive(_) | permission::HookBlock::Symlink { .. })
            );
            let text = match blocked {
                Some(permission::HookBlock::Write(path)) => {
                    Some(unanswered_text(name, &Ask::Edit(path)))
                }
                Some(permission::HookBlock::Sensitive(path)) => Some(format!(
                    "Ryuzi requested permissions to edit {} which is a sensitive file.",
                    path.display()
                )),
                Some(permission::HookBlock::Symlink { path, target }) => Some(format!(
                    "{} resolves through a symlink to {}, which is outside the allowed working directories",
                    path.display(), target.display()
                )),
                _ => None,
            };
            if let Some(text) = text {
                return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied);
            }
        }
        match decision {
            Decision::Allow(grant) => Check::Run(grant),
            Decision::Ask(ask) => Check::Ask(self.question(&judged, call, ask, change)),
            // A search in a folder a Read deny rule denies names the folder
            // (fixtures/context/searches-under-read-deny-print.json, the negative cases).
            Decision::Deny(Denial::Path) if matches!(name, "Glob" | "Grep") => {
                let target = match name {
                    "Glob" => self.glob_target(call).0,
                    _ => self.search_target(call),
                };
                let text = format!("Permission to read {} has been denied.", target.display());
                Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
            }
            // A notebook an Edit deny rule denies names the file
            // (fixtures/authorization/notebook-edit-more-print.json, deny-edit-rule).
            Decision::Deny(Denial::Path) if name == "NotebookEdit" => {
                let path = path.unwrap_or_default();
                let text = format!("Permission to edit {} has been denied.", path.display());
                Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
            }
            Decision::Deny(denial) => {
                self.dangerous_removal = matches!(denial, Denial::DangerousRemoval(_));
                denied(denial)
            }
        }
    }

    fn run_web_fetch(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        cancel: &Cancel,
        protect_result: impl FnOnce(),
        summarize: impl FnOnce(&str) -> Result<Reply, TurnError>,
    ) -> (ToolResult, Report) {
        let fetch = web_fetch::Fetch::parse(call).expect("the checked WebFetch input");
        let (text, error) = match self
            .effects
            .fetch(&fetch, self.tool_results.as_deref(), cancel)
        {
            web_fetch::Fetched::Page(page) => {
                let (prompt, note) = match fetch.summary(&page.text) {
                    Ok(summary) => summary,
                    Err(notice) => {
                        protect_result();
                        return (
                            ToolResult::ran(&call.id, notice, None),
                            Report::Ran {
                                grant,
                                shell: None,
                                change: None,
                            },
                        );
                    }
                };
                if cancel.is_cancelled() {
                    return (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                let reply = summarize(&prompt);
                if cancel.is_cancelled() {
                    return (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                match reply {
                    Ok(reply) => {
                        protect_result();
                        return (
                            ToolResult::ran(
                                &call.id,
                                format!("{}{note}{}", reply.text, page.saved),
                                None,
                            ),
                            Report::Fetched {
                                grant,
                                receipt: page.receipt,
                            },
                        );
                    }
                    Err(TurnError::Interrupted) => {
                        return (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                    }
                    Err(_) => (
                        "The helper Model could not summarize the page.".into(),
                        Some(true),
                    ),
                }
            }
            web_fetch::Fetched::Notice(text) => (text, None),
            web_fetch::Fetched::Error(text) => (text, Some(true)),
            web_fetch::Fetched::Cancelled => {
                return (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
            }
        };
        protect_result();
        (
            ToolResult::ran(&call.id, text, error),
            Report::Ran {
                grant,
                shell: None,
                change: None,
            },
        )
    }

    // The append commits the search. A concurrent policy change affects which
    // definitions are offered, never which names the recorded answer matched.
    fn record_search(
        &self,
        (result, report): (ToolResult, Report),
        names: Vec<&'static str>,
        cancel: &Cancel,
        mut record: impl FnMut(&Message, &Report) -> Result<(), TurnError>,
    ) -> Result<(ToolResult, Report), TurnError> {
        let message = Message::UserBlocks(vec![Content::ToolResult(result.clone())]);
        if cancel.is_cancelled() {
            let rejected = ToolResult::not_run(&result.tool_use_id, REJECTED);
            record(
                &Message::UserBlocks(vec![Content::ToolResult(rejected.clone())]),
                &Report::Rejected,
            )?;
            return Ok((rejected, Report::Rejected));
        }
        record(&message, &report)?;
        self.judged().discovery.loaded.extend(names);
        Ok((result, report))
    }

    #[cfg(test)]
    fn run(&mut self, call: &ToolUse, grant: Grant, cancel: &Cancel) -> (ToolResult, Report) {
        let plan = self.judged().plan.clone();
        self.run_with_plan(call, grant, cancel, &plan, || {}, None)
    }

    /// Runs `call`, which was allowed under `grant`, until it ends or `cancel` is set.
    fn run_with_plan(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        cancel: &Cancel,
        plan: &plan::Plan,
        protect_result: impl FnOnce(),
        capture: Capture<'_>,
    ) -> (ToolResult, Report) {
        let ran =
            |content: String, is_error: Option<bool>| ToolResult::ran(&call.id, content, is_error);
        let failed = |text: String| {
            (
                ToolResult::not_run(&call.id, format!("<tool_use_error>{text}</tool_use_error>")),
                Report::Refused,
            )
        };
        // A file change that no longer applies fails with its text as it is.
        let stale = |text: &str| (ToolResult::not_run(&call.id, text), Report::Refused);
        let (path, root) = {
            let judged = self.judged();
            let path = call
                .file_path()
                .map(|path| judged.places.resolve(Path::new(path)));
            (path, judged.places.root().map(Path::to_path_buf))
        };
        match (call.name.as_str(), path) {
            ("Bash", _) => {
                let command = call.text("command").unwrap_or_default();
                let Some(cwd) = root else {
                    return failed("No working directory to run the command in".into());
                };
                let session = self.session.as_ref().map(|(id, _)| id.clone());
                let session = session.as_deref().unwrap_or_default();
                let shell = ShellCommand {
                    command,
                    cwd: &cwd,
                    timeout: self.timeouts.of(call.input.get("timeout")),
                    interactive: self.judged().interactive.then_some((&call.id, session)),
                };
                let started = Instant::now();
                if call.input.get("run_in_background") == Some(&Value::Bool(true)) {
                    let task = self.effects.start_task(&shell, session);
                    protect_result();
                    return self.started(call, command, grant, task, Start::Asked, started);
                }
                let run = self.effects.bash(&shell, cancel);
                protect_result();
                // Exit or timeout can win before the worker takes the move. Keep
                // the command's result and carry Escape through to the Turn.
                if cancel.foreground().take().and_then(|s| s.requested)
                    == Some(bash::AfterMove::Interrupt)
                {
                    cancel.cancel();
                }
                match run {
                    Ok(ShellRun {
                        moved: Some(task), ..
                    }) => self.started(call, command, grant, Ok(task), Start::Moved, started),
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
                                change: None,
                            },
                        )
                    }
                    Err(error) => failed(error),
                }
            }
            // A Write over an existing file says it updated it, whether the Session read it or
            // not (fixtures/authorization/write-over-and-edit-failures-print.json, existing.txt
            // and unread.txt).
            ("Write", Some(path)) => {
                let existed = self.effects.exists(&path);
                let creating = self.creating_plan(plan, &call.id, &path);
                let (change, note) = match self.change_for(call, &path) {
                    Ok(Applying::Make(change, note)) => (change, note),
                    Ok(Applying::Stale(text)) => return stale(&text),
                    Err(text) => return failed(text),
                };
                // w9-e2-taken reports creation over an empty plan.
                let empty_plan = change.before.as_ref().is_some_and(Vec::is_empty)
                    && self.plan_file(plan, &path, false);
                match self.write_change(plan, &change, grant, creating) {
                    Ok(()) => {
                        let text = match existed && !empty_plan {
                            true => format!(
                                "The file {} has been updated successfully.",
                                path.display()
                            ),
                            false => format!("File created successfully at: {}", path.display()),
                        };
                        self.read.remember(&path, &change.after, true);
                        let report = Report::Ran {
                            grant,
                            shell: None,
                            change: Some(change),
                        };
                        (ran(format!("{text}{note}"), None), report)
                    }
                    Err(error) => failed(error.to_string()),
                }
            }
            ("Read", Some(path)) => self.run_read(call, &path, grant, capture),
            ("Glob", _) => self.run_glob(call, grant, capture),
            ("Grep", _) => self.run_grep(call, grant, capture),
            // An Edit of a file the Session never read runs as any other, its result without the
            // note that the file's state is current; replace_all says it replaced every occurrence
            // (fixtures/authorization/edit-write-remaining-print.json,
            // write-over-and-edit-failures-print.json).
            ("Edit" | "NotebookEdit", Some(path)) => {
                let creating = self.creating_plan(plan, &call.id, &path);
                let (change, note) = match self.change_for(call, &path) {
                    Ok(Applying::Make(change, note)) => (change, note),
                    Ok(Applying::Stale(text)) => return stale(&text),
                    Err(text) => return failed(text),
                };
                match self.write_change(plan, &change, grant, creating) {
                    Ok(()) => {
                        let all = call.input.get("replace_all").and_then(Value::as_bool);
                        let text = match (&change.cell, all) {
                            (Some(cell), _) => cell.result(),
                            (None, Some(true)) => format!(
                                "The file {} has been updated. All occurrences were successfully \
                                 replaced.",
                                path.display()
                            ),
                            _ => format!(
                                "The file {} has been updated successfully.",
                                path.display()
                            ),
                        };
                        self.read.remember(&path, &change.after, note == CURRENT);
                        let report = Report::Ran {
                            grant,
                            shell: None,
                            change: Some(change),
                        };
                        (ran(format!("{text}{note}"), None), report)
                    }
                    Err(error) => failed(error.to_string()),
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

    /// Runs the Monitor `call`, allowed under `grant`: starts its command in the background, to
    /// be watched ([`Actions::watch`]) until it ends, its timeout is reached or a TaskStop call
    /// ends it.
    fn run_monitor(&mut self, call: &ToolUse, grant: Grant) -> (ToolResult, Report) {
        let refused = |text: &str| {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
            (ToolResult::not_run(&call.id, text), Report::Refused)
        };
        let Ok(input) = monitor::input(&call.input) else {
            return refused("Monitor failed due to missing or invalid input");
        };
        let Some(cwd) = self.judged().places.root().map(Path::to_path_buf) else {
            return refused("No working directory to run the command in");
        };
        let session = self.session.as_ref().map(|(id, _)| id.clone());
        let session = session.as_deref().unwrap_or_default();
        let shell = ShellCommand {
            command: input.command,
            cwd: &cwd,
            timeout: Duration::from_secs_f64(input.timeout_ms / 1_000.0),
            interactive: None,
        };
        let started = Instant::now();
        let watch = monitor::Watch::new(started, input.timeout_ms);
        let watch = Arc::new(Mutex::new(watch));
        let task = self.effects.start_monitor(&shell, session, &watch);
        let how = Start::Monitor(input.timeout_ms, watch);
        self.started(call, input.command, grant, task, how, started)
    }

    /// Records a command in the background: its result says where its output goes, in print
    /// mode's words or the interactive shell's, or that a monitor started, and its end is
    /// notified later ([`Actions::notification`]).
    fn started(
        &mut self,
        call: &ToolUse,
        command: &str,
        grant: Grant,
        task: Result<Task, String>,
        how: Start,
        started: Instant,
    ) -> (ToolResult, Report) {
        match task {
            Ok(task) => {
                // A monitor's result has no error member, as recorded
                // (fixtures/background/bg-monitor-print.json, expected.toolResults[1]).
                let (text, is_error, watch) = match how {
                    Start::Moved => (bash::moved(&task.id, &task.file), Some(false), None),
                    Start::Asked => {
                        let interactive = self.judged().interactive;
                        let text = bash::started(&task.id, &task.file, interactive);
                        (text, Some(false), None)
                    }
                    Start::Monitor(timeout, watch) => {
                        (monitor::started(&task.id, timeout), None, Some(watch))
                    }
                };
                let agent = matches!(self.judged().agents, agent::Scope::Child(_));
                self.tasks.push(Started {
                    shell: RunningShell {
                        id: task.id.clone(),
                        description: call.text("description").unwrap_or(command).to_owned(),
                        command: command.to_owned(),
                        started,
                    },
                    task,
                    call: call.id.clone(),
                    agent,
                    watch,
                });
                (
                    ToolResult::ran(&call.id, text, is_error),
                    Report::Ran {
                        grant,
                        shell: None,
                        change: None,
                    },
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
        self.judged()
            .places
            .root()
            .map(Path::to_path_buf)
            .unwrap_or_default()
    }

    fn file_read(&self, judged: &Judgement, path: &Path, own: &[PathBuf]) -> Decision {
        match self.read_decision(judged, path, own) {
            Decision::Ask(Ask::Read(_)) if self.plan_file(&judged.plan, path, false) => {
                Decision::Allow(Grant::PlanFile)
            }
            decision => decision,
        }
    }

    /// The decision for a read of `path`, a file or a folder. A path inside a working directory
    /// that leads elsewhere through a link or a junction is judged by where it leads as well,
    /// against the working directories' own places, so that it widens nothing; the question still
    /// names the path asked for. For a Read, Grep or Glob call, `own` holds the running Session's
    /// folders of saved tool results ([`Actions::own_results`]): a read in one is not asked about
    /// for lying outside the working directories, judged the same way, so that a link in it that
    /// leads out of it asks. Any other judgement of a read passes none. Outside the working
    /// directories a target that does not exist is judged by its nearest existing ancestor
    /// ([`Actions::reached`]); inside one it is left to the read, as before.
    fn read_decision(&self, judged: &Judgement, path: &Path, own: &[PathBuf]) -> Decision {
        let decision = judged.policy.decide_own_read(path, &judged.places, own);
        if decision != Decision::Allow(Grant::Workspace) {
            return decision;
        }
        let (resolved, exists) = match self.effects.resolved(path) {
            Some(resolved) => (resolved, true),
            None if judged.places.holding(path).is_some() => return decision,
            None => match self.reached(path) {
                Some(reached) => reached,
                None => return judged.policy.decide_own_read(path, &judged.places, &[]),
            },
        };
        let resolve = |dir: &PathBuf| self.effects.resolved(dir).unwrap_or_else(|| dir.clone());
        let places = Places {
            working: judged.places.working.iter().map(resolve).collect(),
            home: judged.places.home.clone(),
        };
        let own: Vec<_> = own
            .iter()
            .filter_map(|dir| self.own_place(dir, exists))
            .collect();
        match judged.policy.decide_own_read(&resolved, &places, &own) {
            Decision::Ask(Ask::Read(_)) => Decision::Ask(Ask::Read(path.to_path_buf())),
            decision => decision,
        }
    }

    /// Where an existing `path` leads, itself when through no link.
    fn real(&self, path: &Path) -> Option<PathBuf> {
        self.effects
            .resolved(path)
            .or_else(|| self.effects.exists(path).then(|| path.to_path_buf()))
    }

    /// Where `path` leads, and whether it exists: when it does not, where its nearest existing
    /// ancestor leads with the missing names after it. None when an ancestor is there but cannot
    /// be resolved (a dangling link) or the path cannot be taken apart.
    fn reached(&self, path: &Path) -> Option<(PathBuf, bool)> {
        let mut missing = Vec::new();
        for ancestor in path.ancestors() {
            if let Some(real) = self.real(ancestor) {
                let exists = missing.is_empty();
                return Some((
                    missing.iter().rev().fold(real, |at, name| at.join(name)),
                    exists,
                ));
            }
            if !self.effects.missing_or_regular_file(ancestor) {
                return None;
            }
            missing.push(ancestor.file_name()?);
        }
        None
    }

    /// The place an own folder `dir`, `projects/{projectKey}/{sessionId}/tool-results`, holds
    /// for a read: the resolved `projects` folder joined with the same three names, when the
    /// folder resolves there, through no link or junction below `projects`. None when it
    /// resolves elsewhere, or cannot be resolved while the target `exists`.
    fn own_place(&self, dir: &Path, exists: bool) -> Option<PathBuf> {
        let session = dir.parent()?;
        let key = session.parent()?;
        let expected = self
            .real(key.parent()?)?
            .join(key.file_name()?)
            .join(session.file_name()?)
            .join(dir.file_name()?);
        match self.real(dir) {
            Some(real) => permission::same_path(&real, &expected).then_some(expected),
            None => (!exists).then_some(expected),
        }
    }

    /// The folder a Glob call lists and the pattern it matches there: an absolute pattern's
    /// folder before its first wildcard and the rest of it, else the `path` given, resolved, or
    /// the working directory, with the pattern as given, or, when its leading folders repeat the
    /// end of that folder and are not folders in it, the rest anchored at it; and whether it is
    /// anchored there (static reading of the comparator's bundle, chunk-apeq4vjx.js;
    /// fixtures/context/glob-tool-results-more-print.json).
    fn glob_target(&self, call: &ToolUse) -> (PathBuf, String, bool) {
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
                let folder = self.judged().places.resolve(Path::new(&folder));
                return (folder, rest.to_owned(), false);
            }
        }
        let target = self.search_target(call);
        match search::repeated_folders(pattern, &target) {
            Some((folders, rest))
                if !self.effects.is_dir(
                    &folders
                        .iter()
                        .fold(target.clone(), |path, folder| path.join(folder)),
                ) =>
            {
                (target, rest, true)
            }
            _ => (target, pattern.to_owned(), false),
        }
    }

    /// The file or folder a Grep call searches, or a Glob call lists: the `path` given, resolved
    /// against the working directory, or the working directory.
    fn search_target(&self, call: &ToolUse) -> PathBuf {
        match call.text("path").filter(|path| !path.is_empty()) {
            Some(path) => self.judged().places.resolve(Path::new(path)),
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
        let judged = self.judged();
        matches!(
            judged.policy.decide(Call::Read(path), &judged.places),
            Decision::Deny(Denial::Path)
        )
    }

    /// Runs a Read of the file at `path`: its lines from `offset` for `limit`, or the picture it
    /// holds. Failed Reads leave the Session's earlier file state alone
    /// (fixtures/context/read-tool-results-print.json and read-tool-results-more-print.json).
    fn run_read(
        &mut self,
        call: &ToolUse,
        path: &Path,
        grant: Grant,
        capture: Capture<'_>,
    ) -> (ToolResult, Report) {
        let failed = |text: String| (ToolResult::not_run(&call.id, text), Report::Refused);
        if let Some(text) = read::binary_error(path) {
            return failed(text);
        }
        // Whatever the case of its extension, where NotebookEdit takes '.ipynb' only
        // (fixtures/authorization/notebook-edit-more-print.json, paths, UPPER.IPYNB).
        let is_notebook = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("ipynb"));
        if self.effects.is_dir(path) {
            // A folder named as a notebook fails without its path (the same fixture,
            // read-broken, dir.ipynb).
            return failed(match is_notebook {
                true => "EISDIR: illegal operation on a directory, read".to_owned(),
                false => format!(
                    "EISDIR: illegal operation on a directory, read '{}'",
                    path.display()
                ),
            });
        }
        let number = |key| search::number(&call.input, key).and_then(Result::ok);
        let (offset, limit) = (number("offset"), number("limit"));
        let allow_large = call.input.get("allow_large") == Some(&Value::Bool(true));
        let loaded = if let Some(cap) = read::byte_limit(path, limit, allow_large) {
            self.effects
                .open_read(path)
                .and_then(|(size, file)| read::load(file, size, cap))
        } else {
            self.effects.read(path)
        };
        let bytes = match loaded {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return failed(format!("{MISSING_FILE} {}.", self.cwd().display()))
            }
            Err(error) => return failed(error.to_string()),
        };
        // A limited Read counts as complete only if it stopped short of the limit (static
        // reading of the comparator's bundle, chunk-951pchen.js, function HG).
        let complete = offset.unwrap_or(1) <= 1
            && limit.is_none_or(|limit| {
                !bytes.is_empty() && (bytes.split(|&b| b == b'\n').count() as u64) < limit
            });
        // A notebook is returned whole whatever offset and limit say; none of its failures
        // counts as a Read (fixtures/authorization/notebook-edit-more-print.json, expected.read,
        // readErrors and readLarge).
        let reading = if is_notebook {
            match notebook::read_with_cells(&bytes) {
                Ok((text, cells)) => {
                    if let Some(slot) = capture {
                        *slot = Some(Completion::Notebook(cells));
                    }
                    Reading::Text(if text.is_empty() {
                        NO_CELLS.to_owned()
                    } else {
                        text
                    })
                }
                Err(Unreadable::Invalid(text)) => return failed(text),
                Err(Unreadable::TooLarge(size)) => {
                    return failed(format!(
                        "Notebook content ({}) exceeds maximum allowed size ({}). Use Bash with \
                         jq to read specific portions:\n  cat <notebook_path> | jq '.cells[:20]' \
                         # First 20 cells\n  cat <notebook_path> | jq '.cells[100:120]' # Cells \
                         100-120\n  cat <notebook_path> | jq '.cells | length' # Count total \
                         cells\n  cat <notebook_path> | jq '.cells[] | \
                         select(.cell_type==\"code\") | .source' # All code sources",
                        bash::size(size),
                        bash::size(notebook::READ_LIMIT)
                    ))
                }
            }
        } else {
            let mut text = None;
            let wanted = capture.is_some();
            let reading =
                read::read_selected(path, &bytes, offset, limit, |lines, start, total| {
                    text = wanted.then(|| Completion::Text {
                        content: lines.join("\n"),
                        start,
                        count: lines.len(),
                        total,
                    });
                });
            if let Some(slot) = capture {
                *slot = match &reading {
                    Reading::Image(image) => Some(Completion::Image {
                        media_type: image.media_type.clone(),
                        size: bytes.len(),
                    }),
                    Reading::Text(_) => text,
                };
            }
            reading
        };
        // Read showed the cells, so a subsequent text Edit cannot claim the whole JSON
        // is in context (authorization/notebook-edit-write-tools-print.json, UPPER.IPYNB).
        self.read.remember(path, &bytes, complete && !is_notebook);
        let result = match reading {
            Reading::Text(text) => ToolResult::ran(&call.id, text, None),
            Reading::Image(image) => ToolResult {
                image: Some(image),
                ..ToolResult::ran(&call.id, "", None)
            },
        };
        (
            result,
            Report::Ran {
                grant,
                shell: None,
                change: None,
            },
        )
    }

    /// Runs a Glob listing: the files its pattern matches, least recently modified first, at most
    /// 100 (fixtures/context/glob-tool-results-print.json). A folder given that is missing or not
    /// a folder is refused with the comparator's texts (static reading, chunk-apeq4vjx.js).
    fn run_glob(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        capture: Capture<'_>,
    ) -> (ToolResult, Report) {
        let failed = |text: String| (ToolResult::not_run(&call.id, text), Report::Refused);
        let (target, pattern, at_target) = self.glob_target(call);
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
        let base = self.search_base(&target);
        // A pattern anchored at the folder listed is anchored at the folder the globs are
        // relative to, through the folders between them.
        let pattern = match (at_target, target.strip_prefix(&base)) {
            (true, Ok(between)) if !between.as_os_str().is_empty() => {
                format!("/{}{pattern}", between.to_string_lossy().replace('\\', "/"))
            }
            (true, _) => pattern,
            (false, _) => search::anchored(&pattern),
        };
        let query = FileQuery {
            base,
            pattern,
            target,
        };
        match self.effects.find_files(&query) {
            Ok(SearchResult {
                items: mut found,
                timed_out,
                walked_all,
            }) => {
                if let Some(limit) = timed_out.filter(|_| found.is_empty()) {
                    return failed(search::timeout_error(limit));
                }
                found.retain(|file| !self.read_denied(&file.path));
                let total = found.len();
                let mut names = Vec::new();
                let text = search::glob_listing(
                    found,
                    &cwd,
                    capture.as_ref().map(|_| &mut names),
                    walked_all,
                );
                let text = search::with_timeout_notice(text, timed_out.is_some());
                if let Some(slot) = capture {
                    *slot = Some(Completion::Files { names, total });
                }
                (
                    ToolResult::ran(&call.id, text, None),
                    Report::Ran {
                        grant,
                        shell: None,
                        change: None,
                    },
                )
            }
            Err(message) => failed(search::rejected(&message)),
        }
    }

    /// Runs a Grep search and shapes its result for its mode
    /// (fixtures/context/grep-tool-results-print.json). A path given that is missing is refused
    /// with the comparator's text (static reading, chunk-apeq4vjx.js).
    fn run_grep(
        &mut self,
        call: &ToolUse,
        grant: Grant,
        capture: Capture<'_>,
    ) -> (ToolResult, Report) {
        let (call, note) = read_aliases(call);
        let call = &call;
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
            Ok(SearchResult {
                items: mut hits,
                timed_out,
                ..
            }) => {
                if let Some(limit) = timed_out.filter(|_| hits.is_empty()) {
                    return failed(search::timeout_error(limit));
                }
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
                let text = match (mode, capture) {
                    (search::Mode::Files, Some(slot)) => {
                        let mut names = Vec::new();
                        let text = search::files_text(&hits, paging, &cwd, Some(&mut names));
                        *slot = Some(Completion::Files {
                            names,
                            total: hits.len(),
                        });
                        text
                    }
                    (_, capture) => {
                        if let Some(slot) = capture {
                            *slot = Some(Completion::Matches {
                                mode: if mode == search::Mode::Content {
                                    "content"
                                } else {
                                    "count"
                                },
                                names: search::matched_names(mode, &hits, &cwd),
                            });
                        }
                        search::grep_text(mode, &hits, paging, printing)
                    }
                };
                let text = search::with_timeout_notice(text, timed_out.is_some());
                let text = match note {
                    Some(note) => format!("{text}\n\n{note}"),
                    None => text,
                };
                (
                    ToolResult::ran(&call.id, text, None),
                    Report::Ran {
                        grant,
                        shell: None,
                        change: None,
                    },
                )
            }
            Err(message) => failed(search::rejected(&message)),
        }
    }
}

/// A Grep call with its alias inputs read as the comparator reads them before it checks the call,
/// and the note its result then ends with; any other call as it is.
fn read_aliases(call: &ToolUse) -> (ToolUse, Option<String>) {
    match (call.name == "Grep")
        .then(|| search::grep_aliases(&call.input))
        .flatten()
    {
        Some((input, note)) => (
            ToolUse {
                input,
                ..call.clone()
            },
            Some(note),
        ),
        None => (call.clone(), None),
    }
}

/// Bash's command refinement (chunk-apeq4vjx.js, "command contains control characters")
/// rejects C0 except tab and LF, DEL and C1 (chunk-aesextkh.js, iH). TW in
/// chunk-q7msxwwc.js returns the custom issue as indented JSON.
const BASH_CONTROL_ERROR: &str = r#"InputValidationError: [
  {
    "code": "custom",
    "path": [
      "command"
    ],
    "message": "command contains control characters that would be hidden in the approval dialog"
  }
]"#;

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

fn permission_tool(tool: &str) -> std::borrow::Cow<'_, str> {
    if tool == "WebSearch" {
        format!("WebSearch via {}", web_search::DESTINATION).into()
    } else {
        tool.into()
    }
}

/// The text a denial gives the Model.
fn denial_text(tool: &str, denial: &Denial) -> String {
    let denied = |target: &str| format!("Permission to use {target} has been denied.");
    match denial {
        Denial::Skill(name) => format!(
            "Execute skill: {name}. This skill declares tools of its own, so a person has to \
             approve loading it, and nobody can be asked here."
        ),
        Denial::SkillRule => denied(tool),
        Denial::Command(command) | Denial::Redirection { command, .. } => {
            denied(&format!("Bash with command {command}"))
        }
        Denial::Domain(host) => format!("WebFetch denied access to domain:{host}."),
        Denial::Path => "<tool_use_error>File is in a directory that is denied by your \
                         permission settings.</tool_use_error>"
            .to_owned(),
        // Evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4, cases deny-default and deny-bypass; no
        // fixture records it yet.
        Denial::ReadRule => {
            let verb = match tool {
                "Write" => "written",
                _ => "edited",
            };
            format!(
                "<tool_use_error>File is covered by a Read deny rule in your permission settings \
                 and cannot be {verb}.</tool_use_error>"
            )
        }
        Denial::Plan(path) => format!("Cannot write to {} while in plan mode.", path.display()),
        Denial::DontAsk => format!(
            "Permission to use {tool} has been denied because Ryuzi is running in don't ask \
             mode. {DONT_ASK_GUIDANCE}",
            tool = permission_tool(tool)
        ),
        // The first line as recorded; the prose after the blank line is Ryuzi's own, of the
        // recorded 221 characters.
        Denial::DangerousRemoval(path) => format!(
            "{DANGEROUS_REMOVAL}'{}'\n\n{DANGEROUS_REMOVAL_PROSE}",
            path.display()
        ),
    }
}

/// How the refusal of a removal of the working directory or one of its ancestors starts
/// (fixtures/authorization/default-mode-workspace-removal-print.json).
const DANGEROUS_REMOVAL: &str = "Dangerous rm operation detected: ";
const DANGEROUS_REMOVAL_PROSE: &str = "This command would remove the Session's working \
    directory or a folder that holds it, and Ryuzi refuses that in every permission mode, \
    whatever a rule or a hook allows. Remove only the files that must go, each by its name.";

pub const UNCLEAR_ARITHMETIC: &str = "Ryuzi can't be sure it read this command the way the shell \
    will, so it can't rule out a dangerous removal.";

fn listed(working: &[PathBuf]) -> String {
    working
        .iter()
        .map(|dir| format!("'{}'", dir.display()))
        .collect::<Vec<_>>()
        .join(", ")
}

fn inside_approval(subject: &str, working: &[PathBuf]) -> String {
    format!(
        "{subject} needs approval. The path is inside the working directories \
             for this session ({}), and Ryuzi asks before a shell command creates, changes or \
             removes files there.",
        listed(working)
    )
}

/// The text a call that needs approval gets where nobody can be asked: print mode denies it
/// (fixtures/authorization/bash-default-deny-print.json, write-default-and-accept-edits-print.json
/// and settings/permission-ask-rules-print.json).
pub fn unanswered_text(tool: &str, ask: &Ask) -> String {
    // Each working directory quoted, comma-separated (probe evidence
    // e55720c8-0424-42ce-83e0-e30a2cce3910 with one; fixtures/settings/
    // add-dir-120x40-and-print.json, print-default-mode, with two).
    match ask {
        Ask::UnclearArithmetic => format!(
            "{UNCLEAR_ARITHMETIC} This requires explicit approval. A command that deletes \
             nothing can be sent again in plain syntax that bash and zsh both read, and that \
             is not a workaround. A command that deletes anything, by rm or any other means, \
             needs the user: do not send that part again."
        ),
        Ask::SuspiciousPath(path) => format!(
            "Ryuzi requested permissions to write to {}, which contains a suspicious Windows \
             path pattern that requires manual approval.",
            path.display()
        ),
        Ask::ShellPath {
            command,
            shown,
            working,
            ..
        } => inside_approval(&format!("{command} in '{shown}'"),working),
        Ask::ShellOutside {
            command,
            shown,
            working,
            ..
        } => {
            let preposition = match command.as_str() {
                "Input redirection" => "from",
                "Output redirection" => "to",
                _ => "in",
            };
            let subject = format!("{command} {preposition} '{shown}'");
            if matches!(command.as_str(), "mkdir" | "touch" | "rm" | "rmdir" | "mv" | "cp" | "tee" | "Output redirection") {
                return format!(
                    "{subject} needs approval. The path is outside the working directories for this session ({}). Allowing runs the command as written.",
                    listed(working)
                );
            }
            let action = permission::bash_action(command).unwrap_or("read files in");
            format!(
                "{subject} was blocked. For security, Ryuzi may only {action} the allowed working directories for this session: {}.",
                listed(working)
            )
        }
        Ask::ShellTraversal => "Path contains '..' traversal after a directory segment, which may follow a symlink outside the working directory".into(),
        Ask::OutsidePipe(first) => format!(
            "This Bash command contains multiple operations. The following part requires approval: {first}"
        ),
        Ask::EnvChdir(option) => format!("'env {option}' can't be checked before it runs"),
        Ask::FindAction(option) => format!(
            "find with '{option}' executes commands or modifies files — cannot be auto-allowed by a Bash(find:*) prefix rule"
        ),
        Ask::Command(part) if permission::command_substitution(part) => {
            "A nested command in this command can't be checked before it runs".into()
        }
        Ask::ShellFlags(command) => format!(
            "{command} with flags requires manual approval to ensure path safety. For security, \
             Ryuzi cannot automatically validate {command} commands that use flags, as some \
             flags like --target-directory=PATH can bypass path validation."
        ),
        Ask::Edit(path) => format!(
            "Ryuzi requested permissions to write to {}, but you haven't granted it yet.",
            path.display()
        ),
        Ask::Read(path) => format!(
            "Ryuzi requested permissions to read from {}, but you haven't granted it yet.",
            path.display()
        ),
        Ask::Rule
        | Ask::Mcp
        | Ask::Skill { .. }
        | Ask::ToolSearch { .. }
        | Ask::WebSearch(_)
        | Ask::WebFetch { .. }
        | Ask::Command(_) => {
            format!(
                "Ryuzi requested permissions to use {tool}, but you haven't granted it yet.",
                tool = permission_tool(tool)
            )
        }
    }
}

/// A file as an Edit matches in it and saves it. The comparator reads the file with every CRLF
/// as LF, which is also what Read shows, and saves the edited text with CRLF line ends
/// throughout when CRLF line ends outnumber bare LF ones in the file's first 4096 UTF-16 units;
/// otherwise it saves the text as it stands, a CRLF in new_string included (static reading of
/// its bundle: chunk-z95m62s3.js `lineEndings`, chunk-h8q3eefp.js `!=="CRLF"`; not measured). A
/// Write saves its content as sent (chunk-apeq4vjx.js `savesTextAsSent`). A file that starts
/// with either UTF-16 byte-order mark keeps its bytes as they are.
struct EditText {
    text: Vec<u8>,
    crlf: bool,
}

impl EditText {
    fn of(bytes: &[u8]) -> Self {
        if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
            return Self {
                text: bytes.to_vec(),
                crlf: false,
            };
        }
        let (mut units, mut crlf, mut lf) = (0, 0, 0);
        for (at, &byte) in bytes.iter().enumerate() {
            // A continuation byte belongs to the units counted at its first byte.
            if byte & 0xC0 == 0x80 {
                continue;
            }
            if units >= 4096 {
                break;
            }
            units += if byte >= 0xF0 { 2 } else { 1 };
            if byte == b'\n' {
                match at > 0 && bytes[at - 1] == b'\r' {
                    true => crlf += 1,
                    false => lf += 1,
                }
            }
        }
        Self {
            text: replace_bytes(bytes, b"\r\n", b"\n"),
            crlf: crlf > lf,
        }
    }

    /// How many times `old` occurs in the text.
    fn occurrences(&self, old: &str) -> usize {
        occurrences(&self.text, old.as_bytes())
    }

    /// The bytes to save for the text with every `old` replaced by `new`. Only the replacement
    /// is brought to LF; the text's own bytes, a lone CR before a line end included, are not
    /// read again.
    fn replaced(&self, old: &str, new: &str) -> Vec<u8> {
        let text = replace_bytes(&self.text, old.as_bytes(), &self.lf(new.as_bytes()));
        self.line_ends(text)
    }

    /// The bytes to save for `text` in place of the file's own.
    fn saved(&self, text: Vec<u8>) -> Vec<u8> {
        self.line_ends(self.lf(&text))
    }

    /// `new` as a CRLF file's text holds it, with every CRLF as LF; as sent in any other file.
    fn lf(&self, new: &[u8]) -> Vec<u8> {
        match self.crlf {
            true => replace_bytes(new, b"\r\n", b"\n"),
            false => new.to_vec(),
        }
    }

    /// `text` with the file's line ends: CRLF at every LF in a CRLF file.
    fn line_ends(&self, text: Vec<u8>) -> Vec<u8> {
        match self.crlf {
            true => replace_bytes(&text, b"\n", b"\r\n"),
            false => text,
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

/// A file's lines as the Read tool returns them, from line `offset` for `limit` lines when given:
/// numbered, each number and its line joined by a tab (fixtures/settings/
/// permission-rule-forms-print.json: 'alpha' and LF give '1\talpha\n2\t'), and an empty file as
/// its warning.
pub fn numbered(text: &str, offset: Option<u64>, limit: Option<u64>) -> String {
    read::lines(text, offset, limit)
}

/// What the Read tool returns from line `offset` of a file whose `total` lines end before it.
pub fn past_the_end(offset: impl std::fmt::Display, total: usize) -> String {
    read::past_the_end(offset, total)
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
    pub plan_rejected: bool,
}

/// What takes up the background commands' ends while a request is out ([`Actions::ended_now`]).
pub type EndsNow<'a> = dyn FnMut() -> Vec<Notification> + 'a;

pub enum TurnRequest<'a> {
    /// History to send, denials to retain if a limit stops this round, and what takes up the
    /// background commands' ends while the request is out, followed by the full text
    /// of newly persisted MCP results to count before the next print request.
    Conversation(
        &'a [Message],
        &'a [ToolUse],
        &'a mut EndsNow<'a>,
        Vec<String>,
    ),
    WebFetch(&'a str),
    /// A separate conversation pinned to this Turn's actual responder: a helper's, or a
    /// sub-agent's with its turn, and whether that sub-agent runs apart from the Turn, launched
    /// in the background, so that its usage is the run's and not the Turn's.
    Isolated(
        super::chat::Request,
        Option<&'a super::chat::AgentTurn>,
        bool,
    ),
}

pub enum RecordDetail<'a> {
    Tool(super::session::ToolRecord<'a>),
    Report(&'a Report),
    Directories,
    PlanWrite(&'a Change, Option<PlanFileId>),
    Review(crate::domain::journal::PlanReview),
    Exit(Option<String>, Mode),
}

pub type RecordMessage<'a> =
    dyn FnMut(&Message, Option<RecordDetail<'_>>) -> Result<(), String> + 'a;

/// Runs a Turn from `messages`, the history and the prompt: sends them, and while a reply stops
/// for tool use, decides each of its calls, conformed to its tool's schema, before any effect,
/// runs or refuses it, reports it to `observe`, and sends the results with the next request,
/// followed by a system message naming any working directory an answer added, then, outside the
/// interactive shell, one with the notice of each background command that ended meanwhile,
/// which is then not notified again (evidence 59e84004-62b1-43e6-8509-a3f22015d2aa, o19). The
/// sub-agents the main conversation launched in the background run once its Turn's last reply
/// is recorded, before the Turn is given ([`agent::run_launched`]). The
/// history keeps each call as the reply gives it ([`kept`]). A call that needs approval is put to
/// `ask`. A call the user refuses, or one interrupted by `cancel`, gets the rejection, each later
/// call of the same reply gets the cancellation without running, and the Turn stops there without
/// another request. Words the user adds to a Yes follow the reply's results in the same message,
/// and words added to a No are the reason the refused call is given; either way the Turn goes on.
/// Every tool use the Turn adds to the history has its result: a reply that holds tool uses but
/// stopped for another reason ends the Turn with [`MISSING`] for each, except for a complete
/// interactive Write at the output limit in acceptEdits mode.
///
/// Each message the Turn adds goes to `record` as soon as it is complete (ADR 0010, part 4): a
/// reply's blocks before any of its calls runs, which records each call's start, and each call's
/// result as soon as it has one. A message that cannot be recorded ends the Turn there, before
/// any further call or request.
#[cfg(test)]
pub fn run_turn<E: Effects>(
    actions: &mut Actions<E>,
    messages: &[Message],
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    ask: &mut dyn FnMut(&ToolUse, Inquiry<'_>) -> Answer,
    observe: &mut dyn FnMut(Step<'_>),
    cancel: &Cancel,
    record: &mut RecordMessage<'_>,
) -> Result<Turn, TurnError> {
    run_with_hooks(
        actions,
        messages,
        send,
        ask,
        &mut |step, _| observe(step),
        cancel,
        record,
        &mut |_, _, _| None,
    )
}

type Capture<'a> = Option<&'a mut Option<Completion<'static>>>;
/// The hooks of a call, given its mode and whether a sub-agent made it.
type BeforeTool<'a> = dyn FnMut(&ToolUse, Mode, bool) -> Option<hooks::ToolHooks> + 'a;

#[allow(clippy::too_many_arguments)]
pub fn run_with_hooks<E: Effects>(
    actions: &mut Actions<E>,
    messages: &[Message],
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    ask: &mut dyn FnMut(&ToolUse, Inquiry<'_>) -> Answer,
    observe: &mut dyn FnMut(Step<'_>, Meta),
    cancel: &Cancel,
    record: &mut RecordMessage<'_>,
    before: &mut BeforeTool<'_>,
) -> Result<Turn, TurnError> {
    use super::session::{Refused, SkillDecision, ToolRecord};
    use crate::domain::journal::PlanDecision;
    let mut record = |message: &Message, change: Option<RecordDetail<'_>>| {
        record(message, change)
            .map_err(|why| TurnError::Failed(format!("the Session could not be recorded: {why}")))
    };
    let result =
        |result: &ToolResult| Message::UserBlocks(vec![Content::ToolResult(result.clone())]);
    let plan_exit = |path: Option<PathBuf>, mode| {
        let message = Message::System(plan::exited_plan_mode(path.as_deref()));
        let detail = RecordDetail::Exit(path.map(|p| p.display().to_string()), mode);
        (message, detail)
    };
    // A replacement is the current submission for reminder scans, but the
    // original prompt still names the plan file.
    let submitted = messages
        .iter()
        .rposition(|message| {
            matches!(
                message,
                Message::User(_) | Message::ExpandedPrompt { .. } | Message::UserBlocks(_)
            )
        })
        .unwrap_or(messages.len());
    let prompt = messages
        .iter()
        .rev()
        .find_map(|message| match message {
            Message::User(line) | Message::ExpandedPrompt { line, .. } => Some(line.as_str()),
            _ => None,
        })
        .unwrap_or_default();
    let mut wire = messages.to_vec();
    let mut added = Vec::new();
    let mut denials = Vec::new();
    let mut count_results = Vec::new();
    let mut total: Option<Reply> = None;
    // The shell manages its own queue across Stop continuations. Otherwise we
    // discard unfinished launches here and run new ones after the final reply.
    let launches = {
        let judged = actions.judged();
        judged.agents == agent::Scope::Main && !judged.background_agents
    };
    if launches {
        actions.agents.discard_launches();
    }
    loop {
        // tVi scans before the submitted prompt, even when a files-only
        // rewind put a disk-change note after it. After tools it sees both.
        let history = if total.is_none() {
            &messages[..submitted]
        } else {
            &wire[..]
        };
        let reminder = actions.plan_profile.as_deref().and_then(|profile| {
            actions.prepare_plan(profile, prompt);
            actions.judged().plan_instructions(history)
        });
        if let Some(text) = reminder {
            let reminder = Message::System(text);
            record(&reminder, None)?;
            added.push(reminder.clone());
            wire.push(reminder);
        } else if actions.judged().plan.exit_pending && plan::reminders(history).count > 0 {
            // nVi: a prior exit (including approval) closes this reminder.
            let path = actions.plan_exit_path();
            let judged = actions.judged();
            let mode = judged.shell_mode();
            if judged.plan.exit_pending && mode != Mode::Plan {
                let (exit, detail) = plan_exit(path, mode);
                record(&exit, Some(detail))?;
                added.push(exit.clone());
                wire.push(exit);
            }
        }
        if !cancel.start(Worker::Reply) {
            return Ok(Turn {
                reply: total.ok_or(TurnError::Cut)?,
                messages: added,
                denials,
                stopped: true,
                plan_rejected: false,
            });
        }
        let reply = send(TurnRequest::Conversation(
            &wire,
            &denials,
            &mut || actions.ended_now(),
            std::mem::take(&mut count_results),
        ))?;
        let model = reply.model.clone();
        let mut calls: Vec<ToolUse> = reply
            .content
            .iter()
            .filter_map(|block| match block {
                Content::ToolUse(call) => Some(conform(call, &TOOLS)),
                _ => None,
            })
            .collect();
        // max-tokens-tool-120x40.json covers only the interactive acceptEdits
        // case. Dispatch through the ordinary hooks, checks and permissions.
        let tool_use = reply.stop_reason.as_deref() == Some("tool_use")
            || (reply.complete_write_at_limit() && {
                let judged = actions.judged();
                judged.interactive
                    && judged.shell_mode() == Mode::AcceptEdits
                    && !matches!(judged.agents, agent::Scope::Child(_))
            });
        if tool_use && !calls.is_empty() {
            cancel.start(Worker::Tools);
        }
        let blocks =
            (!reply.content.is_empty()).then(|| Message::AssistantBlocks(reply.content.clone()));
        let turn = match total.take() {
            Some(total) => total.followed_by(reply),
            None => reply,
        };
        if let Some(blocks) = &blocks {
            record(blocks, None)?;
        }
        added.extend(blocks.clone());
        if calls.is_empty() || !tool_use {
            if !calls.is_empty() {
                let missing = calls
                    .iter()
                    .map(|call| Content::ToolResult(ToolResult::not_run(&call.id, MISSING)))
                    .collect();
                let missing = Message::UserBlocks(missing);
                record(&missing, None)?;
                added.push(missing);
            }
            if launches {
                agent::run_launched(
                    actions,
                    send,
                    cancel,
                    &mut denials,
                    before,
                    observe,
                    ask,
                    &mut |_, _| Ok(()),
                );
            }
            return Ok(Turn {
                reply: turn,
                messages: added,
                denials,
                stopped: false,
                plan_rejected: false,
            });
        }
        total = Some(turn);
        wire.extend(blocks);
        let mut results = Vec::new();
        let mut post_notes = Vec::new();
        let mut skills = Vec::new();
        let mut announcements = Vec::new();
        let mut reminders = Vec::new();
        let mut directories = Vec::new();
        let mut exited_plan = None;
        let mut said = Vec::new();
        let mut stopped = false;
        let mut rejected_write = false;
        let mut plan_rejected = false;
        #[cfg(any(test, feature = "testing"))]
        cancel.pause_step(ToolStep::Ready);
        for call in &mut calls {
            if stopped {
                let write = rejected_write && call.name == "Write";
                let reason = if write { REJECTED } else { CANCELLED };
                let cancelled = ToolResult::not_run(&call.id, reason);
                let detail = write.then_some(RecordDetail::Tool(ToolRecord::RejectedWrite));
                record(&result(&cancelled), detail)?;
                if write {
                    observe(
                        Step::Answered(call, &cancelled, &Report::Rejected),
                        Meta::Ordinary,
                    );
                }
                results.push(Content::ToolResult(cancelled));
                continue;
            }
            let mut review = None;
            let mut tool_record = None;
            let mut discovered = None;
            let mut committing = None;
            let (hook_revision, mode, child) = {
                let judged = actions.judged();
                let child = matches!(judged.agents, agent::Scope::Child(_));
                (judged.mode_revision, judged.shell_mode(), child)
            };
            // A tool that cannot be called here runs no hook.
            let offered = {
                let judged = actions.judged().clone();
                actions.callable(&call.name, &judged, &model)
            };
            let hooks::ToolHooks {
                before: verdict,
                after,
                post_progress,
            } = if cancel.stopped() || !offered {
                None
            } else {
                before(call, mode, child)
            }
            .unwrap_or_default();
            // A stopped guard never counts as a pass: its call does not run.
            let hook_stopped = cancel.hooks.is_set();
            // A hook allow can settle a call before dontAsk refuses it. Plan
            // keeps the ordinary approval question (ha-dontask and ha-plan,
            // measurement n98, evidence 70aa0bac).
            let verdict = verdict.filter(|v| mode != Mode::Plan || !matches!(v, Verdict::Allow(_)));
            let mut duration = Duration::ZERO;
            let mut selection = None;
            let mut meta = Meta::Ordinary;
            // A call that ended before its check was read leaves no mark for the next one.
            actions.dangerous_removal = false;
            actions.safety_check = false;
            // The hooks come before the decision: it is made on the rules as they are once the
            // hooks have ended, which the user may have changed while one ran. A mode changed
            // meanwhile is told by the revision read before them.
            let mut initial = verdict.as_ref().map(|verdict| {
                let judged = actions.judged().clone();
                let (decision, details) = actions.check_hooked(call, verdict, judged, &model);
                meta = details;
                (decision, hook_revision)
            });
            let call = &*call;
            let (answered, report) = loop {
                if cancel.stopped() || hook_stopped {
                    break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                // An answer grants this call even if the user has already cycled
                // again. An automatic decision lasts only until dispatch.
                let (decision, revision) = initial.take().unwrap_or_else(|| match &verdict {
                    // A hook's ask outlasts a mode change: the call is judged with it again.
                    Some(asked @ Verdict::Ask(_)) => {
                        let judged = actions.judged().clone();
                        let revision = judged.mode_revision;
                        let (decision, details) =
                            actions.check_hooked(&mut call.clone(), asked, judged, &model);
                        meta = details;
                        (decision, revision)
                    }
                    _ => {
                        let revision = actions.judged().mode_revision;
                        (actions.check_for(call, &model), revision)
                    }
                });
                let skill_body = actions.skill_body.take();
                let dangerous_removal = std::mem::take(&mut actions.dangerous_removal);
                let safety_check = std::mem::take(&mut actions.safety_check);
                if revision != actions.judged().mode_revision
                    && !matches!(verdict, Some(Verdict::Block(_)))
                {
                    meta = Meta::Ordinary;
                    continue;
                }
                let automatic = matches!(decision, Check::Run(_));
                let bash_rule_prompt = call.name == "Bash"
                    && matches!(
                        &decision,
                        Check::Ask(Question {
                            ask: Ask::Command(_),
                            offer: Offer::Rule(_),
                            ..
                        })
                    );
                if cancel.stopped() || (call.name == "ToolSearch" && cancel.is_cancelled()) {
                    break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                let grant = match decision {
                    Check::RefuseSkill { result, disabled } => {
                        tool_record = Some(if disabled {
                            ToolRecord::Disabled(call.text("skill").expect("validated skill name"))
                        } else {
                            ToolRecord::Unknown
                        });
                        break (result, Report::Refused);
                    }
                    Check::Run(grant) => grant,
                    Check::Refuse(mut result, report) => {
                        let name = &call.name;
                        if !child
                            && report == Report::Refused
                            && name.starts_with("mcp__")
                            && result.content == format!(
                                "<tool_use_error>Error: No such tool available: {name}</tool_use_error>"
                            )
                        {
                            if let Some(reason) = actions.mcp.as_mut().and_then(|client| {
                                let server = client.refused_server(name)?;
                                client.retry_unavailable(&server, cancel)
                            }) {
                                result.content = format!(
                                    "<tool_use_error>Error: No such tool available: {name}. {reason}</tool_use_error>"
                                );
                            }
                            if cancel.is_cancelled() {
                                break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                            }
                        }
                        tool_record = match meta {
                            _ if dangerous_removal => Some(ToolRecord::DangerousRemoval),
                            _ if safety_check => Some(ToolRecord::Refused(Refused::SafetyCheck)),
                            Meta::Blocked => Some(ToolRecord::Refused(Refused::HookBlocked)),
                            Meta::Asked => Some(ToolRecord::Refused(Refused::HookAsked)),
                            _ => None,
                        };
                        break (result, report);
                    }
                    Check::ModeDenied(result) => break (result, Report::Denied),
                    Check::Collect(item) => {
                        let answer = ask(call, Inquiry::Collect(&item));
                        break question::result(&call.id, &item, answer);
                    }
                    Check::ApprovePlan(approval) => {
                        let answer = ask(call, Inquiry::Plan(&approval));
                        match answer {
                            Answer::Recheck => continue,
                            Answer::Unanswerable => {
                                break (
                                    ToolResult::not_run(
                                        &call.id,
                                        unanswered_text(&call.name, &Ask::Rule),
                                    ),
                                    Report::Denied,
                                )
                            }
                            Answer::PlanApproved { mode, feedback } => {
                                if let Some(words) = feedback {
                                    said.push(Content::Text(words));
                                }
                                exited_plan = Some((approval.path.clone(), mode));
                                let result = plan::approved_result(&call.id, &approval);
                                review = Some(approval.approved(mode));
                                break (
                                    result,
                                    Report::Ran {
                                        grant: Grant::Rule(Source::Session),
                                        shell: None,
                                        change: None,
                                    },
                                );
                            }
                            Answer::NoWith(words) => {
                                review =
                                    Some(approval.review(PlanDecision::Feedback(words.clone())));
                                break (
                                    ToolResult::not_run(&call.id, format!("{DECLINED}{words}")),
                                    Report::Declined,
                                );
                            }
                            _ => {
                                plan_rejected = true;
                                review = Some(approval.review(PlanDecision::Stopped));
                                break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                            }
                        }
                    }
                    Check::Ask(question) => match ask(call, Inquiry::Permission(&question)) {
                        Answer::Recheck => continue,
                        Answer::PlanEntered if call.name == plan::ENTER.name => {
                            // The answer is the effect. A later interrupt or mode change
                            // cannot undo it, even before the worker receives the answer.
                            break plan::entered(&call.id, Grant::Rule(Source::Session));
                        }
                        Answer::Yes | Answer::YesWith(_) | Answer::Granted(..)
                            if call.name == plan::ENTER.name =>
                        {
                            break plan::unanswered(&call.id);
                        }
                        Answer::Unanswerable
                            if matches!(
                                question.ask,
                                Ask::Skill {
                                    declares_tools: true,
                                    ..
                                }
                            ) =>
                        {
                            let name = call.text("skill").expect("validated skill name");
                            tool_record = Some(ToolRecord::Denied);
                            let text = denial_text("Skill", &Denial::Skill(name.into()));
                            break (ToolResult::not_run(&call.id, text), Report::Denied);
                        }
                        Answer::Unanswerable => {
                            let ask = match (&verdict, &question.ask) {
                                (
                                    Some(Verdict::Allow(_)),
                                    Ask::ShellOutside { .. } | Ask::OutsidePipe(_),
                                ) if matches!(meta, Meta::Unanswered) => &Ask::Rule,
                                (_, ask) => ask,
                            };
                            // Only a path's approval without a hook's word is recorded; the
                            // other unanswered questions keep their plain record.
                            if matches!(verdict, None | Some(Verdict::Pass))
                                && matches!(ask, Ask::ShellPath { .. } | Ask::ShellOutside { .. })
                            {
                                tool_record = Some(ToolRecord::Refused(Refused::Unanswered));
                            }
                            let text = match call.name == monitor::SPEC.name {
                                true => actions.monitor_unanswered(ask),
                                false => unanswered_text(&call.name, ask),
                            };
                            break (ToolResult::not_run(&call.id, text), Report::Denied);
                        }
                        Answer::Yes => Grant::Rule(Source::Session),
                        Answer::YesWith(words) => {
                            said.push(Content::Text(words));
                            Grant::Rule(Source::Session)
                        }
                        Answer::Granted(grant, added) => {
                            directories.extend(added);
                            grant
                        }
                        // subagent-write-modes-120x40, plan, esc-clean: decline this
                        // Write and let the agent report the denial to its caller.
                        Answer::No
                            if child
                                && call.name == "Write"
                                && actions.judged().shell_mode() == Mode::Plan =>
                        {
                            let text = "Permission for this tool use was denied.";
                            break (ToolResult::not_run(&call.id, text), Report::Denied);
                        }
                        Answer::No if call.name == "Write" => {
                            rejected_write = true;
                            tool_record = Some(ToolRecord::RejectedWrite);
                            break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                        }
                        Answer::No
                        | Answer::PlanEntered
                        | Answer::Selected(_)
                        | Answer::Chat(_)
                        | Answer::PlanApproved { .. } => {
                            break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected)
                        }
                        Answer::NoWith(said) => {
                            break (
                                ToolResult::not_run(&call.id, format!("{DECLINED}{said}")),
                                Report::Declined,
                            )
                        }
                    },
                };
                // A call starts under the mode in force at this last check.
                // A change after it reaches the next call. Keep the plan
                // snapshot for the write without holding the lock across I/O.
                let (plan, mode) = {
                    let judged = actions.judged();
                    if automatic && judged.mode_revision != revision {
                        meta = Meta::Ordinary;
                        continue;
                    }
                    (judged.plan.clone(), judged.shell_mode())
                };
                if let Some(body) = skill_body {
                    let name = call.text("skill").expect("validated skill name");
                    // ADR 0055. Permission covers this load alone, never the declared tools.
                    let decision = match (automatic, grant) {
                        (false, Grant::Rule(Source::Local)) => SkillDecision::Saved,
                        (false, _) => SkillDecision::Once,
                        (true, Grant::Rule(source)) => SkillDecision::Rule(source),
                        (true, _) => SkillDecision::Config,
                    };
                    skills.push((&call.id, Content::Text(body)));
                    tool_record = Some(ToolRecord::Loaded(name, decision));
                    break (
                        ToolResult::ran(&call.id, format!("Launching skill: {name}"), None),
                        Report::Ran {
                            grant,
                            shell: None,
                            change: None,
                        },
                    );
                }
                let worker = if is_web_tool(&call.name) {
                    Worker::Web
                } else {
                    Worker::Tools
                };
                if !cancel.start(worker) {
                    break (ToolResult::not_run(&call.id, REJECTED), Report::Rejected);
                }
                observe(Step::Running(&call.id), meta);
                #[cfg(any(test, feature = "testing"))]
                cancel.pause_step(ToolStep::Running);
                if matches!(call.name.as_str(), "Write" | "Edit" | "NotebookEdit") {
                    #[cfg(any(test, feature = "testing"))]
                    cancel.pause_file(false);
                    committing = Some(Ok(cancel.begin_result()?));
                }
                // Bash and web calls take the guard after I/O, before building
                // their result. Replacement can close an in-flight call, but
                // cannot separate a returned result from its append and Answered.
                let mut protect_result = || committing = Some(cancel.begin_result());
                let started = after.as_ref().map(|_| Instant::now());
                let outcome = if call.name == "ToolSearch" && cancel.is_cancelled() {
                    (ToolResult::not_run(&call.id, REJECTED), Report::Rejected)
                } else if call.name == "ToolSearch" {
                    let search = actions
                        .judged()
                        .search(call, actions.has_shell(), &model)
                        .expect("ToolSearch input checked before approval");
                    discovered = Some(search.names);
                    (
                        ToolResult::ran(&call.id, search.text, None),
                        Report::Ran {
                            grant,
                            shell: None,
                            change: None,
                        },
                    )
                } else if tasks::is_task(&call.name) {
                    actions.judged().run_task(call, grant, &mut tool_record)
                } else if call.name == bash::STOP.name {
                    let (result, report, stopped) = actions.run_stop(call, grant);
                    // The stop is told as soon as it happened, before the result an interruption
                    // can cut, so that the shell shows what the Actions hold; the call's own
                    // Answered still follows it.
                    if let Some(stopped) = &stopped {
                        observe(Step::Stopped(stopped), meta);
                    }
                    (result, report)
                } else if call.name == plan::ENTER.name {
                    // Only a call already in plan mode can succeed without the shell.
                    if automatic && mode == Mode::Plan && grant == Grant::Mode {
                        plan::entered(&call.id, grant)
                    } else {
                        plan::unanswered(&call.id)
                    }
                } else if call.name == monitor::SPEC.name {
                    let outcome = actions.run_monitor(call, grant);
                    protect_result();
                    outcome
                } else if call.name == agent::SPEC.name {
                    agent::run_with_questions(
                        actions,
                        call,
                        grant,
                        send,
                        cancel,
                        &mut denials,
                        before,
                        ask,
                    )?
                } else if call.name.starts_with("mcp__") {
                    actions.run_mcp(
                        call,
                        grant,
                        &model,
                        &mut announcements,
                        &mut count_results,
                        cancel,
                    )
                } else if call.name == "WebSearch" {
                    web_search::run(call, grant, cancel, |search, interrupt| {
                        let reply = actions.effects.web_search(search, interrupt);
                        protect_result();
                        reply
                    })
                } else if call.name == "WebFetch" {
                    actions.run_web_fetch(call, grant, cancel, protect_result, |prompt| {
                        send(TurnRequest::WebFetch(prompt))
                    })
                } else {
                    let capture = after.as_ref().filter(|_| !child).map(|_| &mut selection);
                    actions.run_with_plan(call, grant, cancel, &plan, protect_result, capture)
                };
                if let (
                    Report::Ran {
                        grant: Grant::Rule(source),
                        shell: Some(_),
                        ..
                    },
                    crate::domain::action::Outcome::Ran(Some(false)),
                ) = (&outcome.1, outcome.0.outcome)
                {
                    if bash_rule_prompt || *source == Source::CliArg && actions.judged().interactive
                    {
                        tool_record = Some(ToolRecord::Bash {
                            source: *source,
                            no_output_expected: bash::no_output_expected(
                                call.text("command").unwrap_or_default(),
                            ),
                        });
                    }
                }
                if let Some(started) = started {
                    duration = started.elapsed();
                }
                #[cfg(any(test, feature = "testing"))]
                cancel.pause_file(true);
                break outcome;
            };
            // A start is told before the call's result, as print mode's stream-json writes it
            // (fixtures/background/bg-start-1-print.json, taskRecords 3 and 4).
            let began = (needs_shell(&call.name) || call.name == agent::SPEC.name)
                .then(|| actions.began(&call.id))
                .flatten();
            if let Some(began) = &began {
                observe(Step::Began(began), meta);
            }
            let committing = committing.unwrap_or_else(|| cancel.begin_result())?;
            if call.name == "Bash" && matches!(report, Report::Ran { .. }) {
                cancel.dispatch().returned_bash = Some(call.id.clone());
            }
            #[cfg(any(test, feature = "testing"))]
            cancel.pause_step(ToolStep::Returned);
            let (answered, report) = if let Some(names) = discovered {
                actions.record_search((answered, report), names, cancel, |m, report| {
                    record(m, Some(RecordDetail::Report(report)))
                })?
            } else {
                let change = match &report {
                    Report::Ran {
                        grant: Grant::PlanFile,
                        change,
                        ..
                    } if call.name == "Write" => change
                        .as_ref()
                        .map(|change| RecordDetail::PlanWrite(change, actions.judged().plan.owned)),
                    _ => Some(RecordDetail::Report(&report)),
                };
                if call.name.starts_with("mcp__") {
                    tool_record = match &report {
                        Report::Mcp { grant, blocks, .. } => Some(ToolRecord::Mcp(
                            Some(*grant),
                            blocks.clone().map(Value::Array),
                        )),
                        Report::Denied => Some(ToolRecord::Mcp(None, None)),
                        _ => None,
                    };
                }
                if call.name == bash::STOP.name {
                    let ran = matches!(report, Report::Ran { .. });
                    tool_record = bash::stop_record(&answered.content, ran).map(ToolRecord::Stop);
                }
                // A start's object, as the recordings' journals keep it
                // (fixtures/background/bg-start-1-print.json, expected.journal). A sub-agent's
                // launch is recorded as an ordinary result.
                if let Some(began) = began.as_ref().filter(|began| began.launched.is_none()) {
                    tool_record = Some(ToolRecord::Background(start_record(call, began, &model)));
                }
                let changed_task = match &tool_record {
                    Some(ToolRecord::Task { task, .. }) => Some(task.clone()),
                    _ => None,
                };
                let detail = if let Some(metadata) = tool_record {
                    Some(RecordDetail::Tool(metadata))
                } else if let Some(review) = review {
                    review.echo(wire.last_mut().unwrap(), &call.id);
                    review.echo(added.last_mut().unwrap(), &call.id);
                    Some(RecordDetail::Review(review))
                } else {
                    change
                };
                if call.name == "Bash" {
                    cancel.dispatch().returned_bash = None;
                }
                record(&result(&answered), detail)?;
                if let Some(task) = changed_task {
                    actions.judged().task_list.apply(task);
                }
                (answered, report)
            };
            if matches!(report, Report::Denied | Report::RedirectionDenied(_)) {
                denials.push(call.clone());
            }
            #[cfg(any(test, feature = "testing"))]
            cancel.pause_step(ToolStep::Recorded);
            if let (Some(after), Report::Ran { shell, change, .. }) = (after, &report) {
                use crate::domain::action::Outcome::Ran;
                let completion = match (shell, change, answered.outcome) {
                    (Some(run), _, Ran(Some(false))) => Some(Completion::Bash(run)),
                    (Some(run), _, Ran(Some(true)))
                        if !child && !run.timed_out && run.code.is_some() =>
                    {
                        Some(Completion::Failure(&answered.content))
                    }
                    (_, Some(change), Ran(None)) if !child => Some(Completion::Change(change)),
                    (_, _, Ran(None)) => selection,
                    _ => None,
                };
                if let Some(completion) = completion {
                    let progress = post_progress.unwrap_or_else(|| Box::new(|_, _| {}));
                    post_notes.extend(after(call, completion, duration, progress));
                }
            }
            // An end that came while the call ran, or that its check took up, is told before its
            // result (fixtures/background/background-task-read-print.json, bs-read-ended;
            // bk-stop-ended-print.json, stdout.taskRecordsRelativeToTaskStopUser).
            for ended in actions.ended_now() {
                observe(Step::Ended(&ended), Meta::Ordinary);
            }
            observe(Step::Answered(call, &answered, &report), meta);
            drop(committing);
            results.push(Content::ToolResult(answered));
            // Keep Read attachments in discovery order after the whole batch.
            if call.name == "Read" && matches!(report, Report::Ran { .. }) {
                actions.discover_skills(call, &mut announcements);
                let attached = actions.after_read(call);
                if !attached.is_empty() {
                    let shown: Vec<String> = attached
                        .iter()
                        .map(|(path, _)| actions.shown(path))
                        .collect();
                    let loaded: Vec<Content> = attached
                        .iter()
                        .map(|(path, text)| Content::Text(nested_reminder(path, text)))
                        .collect();
                    // A replacement can interrupt the interactive batch. Its
                    // log needs these now to finish with synthetic results.
                    if actions.judged().interactive {
                        record(&Message::UserBlocks(loaded.clone()), None)?;
                    }
                    reminders.extend(loaded);
                    observe(Step::Loaded(&call.id, &shown), meta);
                }
            }
            stopped = report == Report::Rejected;
            #[cfg(any(test, feature = "testing"))]
            cancel.pause_step(ToolStep::Answered);
        }
        // A tool a list change added in a Turn whose Model had no tool search is announced after
        // the calls of the first reply of a Model with tool search, which could not call it.
        let pending = actions.judged().announce_added(&model);
        announcements.extend(pending.map(Message::System));
        // The journal keeps one linked record per load. On the wire all results precede text.
        for (id, body) in skills {
            record(
                &Message::UserBlocks(vec![body.clone()]),
                Some(RecordDetail::Tool(ToolRecord::Body(id))),
            )?;
            results.push(body);
        }
        if !reminders.is_empty() && !actions.judged().interactive {
            record(&Message::UserBlocks(reminders.clone()), None)?;
        }
        results.extend(reminders);
        // Words added to a Yes come after every result of the reply, since a request's text must
        // follow all its tool_result blocks (the Messages API's tool-use rules; more than one call
        // is not measured).
        if !said.is_empty() {
            record(&Message::UserBlocks(said.clone()), None)?;
            results.extend(said);
        }
        if !stopped && !cancel.stopped() && actions.judged().interactive {
            // The shell journals the batch while handing it to this request.
            let mut prompts = Ok(Vec::new());
            observe(Step::TakePrompts(&mut prompts), Meta::Ordinary);
            for prompt in prompts.map_err(TurnError::Failed)? {
                results.push(prompt.block);
                post_notes.extend(prompt.notes);
            }
        }
        // The shell can take Escape before it takes the prompt handoff.
        stopped |= cancel.stopped();
        let mut messages = vec![Message::UserBlocks(results)];
        for note in post_notes {
            record(&note, None)?;
            messages.push(note);
        }
        // Like the initial listing, these go to the Provider without a journal or screen event.
        messages.extend(announcements);
        if let Some((plan_path, mode)) = exited_plan {
            let (exited, detail) = plan_exit(plan_path, mode);
            record(&exited, Some(detail))?;
            messages.push(exited);
        }
        if !directories.is_empty() {
            let update = Message::System(directories_added(&directories));
            record(&update, Some(RecordDetail::Directories))?;
            messages.push(update);
        }
        if !stopped {
            for ended in actions.ended_now() {
                observe(Step::Ended(&ended), Meta::Ordinary);
            }
            for ended in actions.ended_within_turn() {
                let notice = Message::System(ended.notice);
                record(&notice, None)?;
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
                plan_rejected,
            });
        }
        wire.extend(messages);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_turn<E: Effects>(
        actions: &mut Actions<E>,
        messages: &[Message],
        send: &mut dyn FnMut(&[Message]) -> Result<Reply, TurnError>,
        ask: &mut dyn FnMut(&ToolUse, &Question) -> Answer,
        observe: &mut dyn FnMut(Step<'_>),
        cancel: &Cancel,
        record: &mut dyn FnMut(&Message) -> Result<(), String>,
    ) -> Result<Turn, TurnError> {
        super::run_turn(
            actions,
            messages,
            &mut |request| match request {
                TurnRequest::Conversation(messages, ..) => send(messages),
                _ => unreachable!("no helper requests in these tests"),
            },
            &mut |call, inquiry| match inquiry {
                Inquiry::Permission(question) => ask(call, question),
                Inquiry::Collect(_) | Inquiry::Plan(_) => unreachable!("expected permission"),
            },
            observe,
            cancel,
            &mut |message, _| record(message),
        )
    }
    use crate::application::session::{Refused, ToolRecord};
    use crate::domain::action::Outcome;
    use crate::domain::permission::{Launch, SourceSettings};
    use crate::domain::turn::{Timeline, Usage};
    use std::collections::HashMap;
    use std::time::Instant;

    fn hook_bash(
        policy: Policy,
        command: &str,
        verdict: Verdict,
    ) -> (Vec<String>, ToolUse, Report, Meta) {
        let mut memory = Memory::default();
        let mut actions = Actions::new(policy, places(), &mut memory);
        let bash = hook_command(command);
        let mut replies = [
            reply(vec![Content::ToolUse(bash)], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut verdict = Some(verdict);
        let mut answered = None;
        run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |step, meta| {
                if let Step::Answered(call, _, report) = step {
                    answered = Some((call.clone(), report.clone(), meta));
                }
            },
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| {
                Some(hooks::ToolHooks {
                    before: verdict.take(),
                    ..Default::default()
                })
            },
        )
        .unwrap();
        let (call, report, meta) = answered.unwrap();
        (memory.commands, call, report, meta)
    }

    fn hook_command(command: &str) -> ToolUse {
        call(
            "b",
            "Bash",
            &serde_json::json!({"command":command}).to_string(),
        )
    }

    fn hook_outside(command: &str, allowed: bool) {
        use crate::adapters::output::tools::Local;
        let root = std::env::current_dir().unwrap().join("src");
        let outside = root
            .parent()
            .unwrap()
            .join("outside")
            .to_string_lossy()
            .replace('\\', "/");
        let command = command
            .replace("OUT", &outside)
            .replace("BACK", &outside.replace('/', "\\"));
        let call = hook_command(&command);
        for mode in [Mode::Default, Mode::DontAsk] {
            let mut policy = Policy::default();
            policy.mode = mode;
            let places = Places {
                working: vec![root.clone()],
                home: Some(root.parent().unwrap().to_owned()),
            };
            let home = places.home.as_deref().unwrap().to_str().unwrap();
            let local = Local::new(|key| (key == "HOME").then(|| home.to_owned()), false);
            let mut actions = Actions::new(policy, places, local);
            let plain = actions.check(&call);
            let hooked = actions.check_with_rule(&call, true);
            if allowed && matches!(plain, Check::Run(_)) {
                assert_eq!(hooked, plain);
                continue;
            }
            assert!(
                matches!(
                    (allowed, mode, &hooked),
                    (true, _, Check::Run(Grant::Rule(Source::Session)))
                        | (false, Mode::Default, Check::Ask(_))
                        | (false, Mode::DontAsk, Check::ModeDenied(_))
                ),
                "{command} {mode:?}: {hooked:?}"
            );
            assert_eq!(actions.check(&call), plain);
        }
    }

    #[test]
    fn hook_shell_targets() {
        let places = Places {
            working: vec![std::env::current_dir().unwrap()],
            home: None,
        };
        let local = crate::adapters::output::tools::Local::new(|_| None, false);
        let allowed = |command| {
            Policy::default()
                .allow_hook_shell(command, &places, local.shell_home(), |p, d| {
                    local.bash_path(p, d)
                })
                .is_ok()
        };
        for command in [
            "touch a",
            "echo cd",
            "git config key value",
            "python -c 'pass'",
        ] {
            assert!(allowed(command), "{command}");
        }
        for command in [
            "cd .git && touch config",
            "(cd .git; touch config)",
            "pushd x",
            "touch a && popd",
            "touch .git/config",
            "tee .env",
        ] {
            assert!(!allowed(command), "{command}");
        }
    }

    #[test]
    fn hook_shell_outside() {
        for command in [
            "mkdir OUT/new",
            "touch OUT/file",
            "rm OUT/file",
            "rmdir OUT/dir",
            "cp file OUT/copy",
            "mv file OUT/moved",
            "cp OUT/file copy",
            "mkdir -p OUT/a/b OUT/c && touch OUT/c/file",
            "mkdir OUT/a | mkdir OUT/b",
            "rm -rf OUT/dir",
            "cat OUT/file | ls OUT",
            "echo hb > OUT/file",
            "cat 'OUT/a file' >OUT/file",
            "mkdir OUT/a && cat OUT/a/file",
        ] {
            hook_outside(command, true);
        }
    }

    // hc-out-a
    #[test]
    fn hook_shell_chmod() {
        hook_outside("chmod 600 OUT/file", true);
    }

    // hc-out-b, hc-out-c
    #[test]
    fn hook_shell_reference() {
        hook_outside("touch --reference=OUT/file local", true);
        hook_outside("touch -rOUT/file local", true);
    }

    // hc-out-d
    #[test]
    fn hook_shell_parent() {
        hook_outside("touch ../outside/file", true);
        hook_outside("touch OUT/sub/../file", false);
    }

    #[test]
    fn hook_shell_named_parent_no_grant() {
        for command in [
            "touch sub/../config",
            "cat sub/../secret.txt",
            "touch ~/sub/../config",
            "touch $HOME/sub/../config",
            "echo -n && touch sub/../config",
        ] {
            hook_no_grant(command);
        }
    }

    // hc-out-e, hc-out-f
    #[test]
    fn hook_shell_home() {
        hook_outside("touch $HOME/file", true);
        hook_outside("touch ~/file", true);
    }

    #[test]
    fn hook_shell_uncertain_home_no_grant() {
        for command in ["touch $HOME/config", "rm -rf ~/ws", "touch -c ~/file"] {
            for home in [None, Some("BASE/project"), Some("BASE/project/ws/.git")] {
                hook_no_grant_with_home(command, home);
            }
        }
    }

    #[test]
    fn hook_shell_empty_home_no_grant() {
        hook_no_grant("chmod 600 ~/");
        hook_no_grant("touch $HOME/");
        hook_no_grant("touch ~/.");
    }

    // hc-out-g, hc-out-h, hc-out-a
    #[test]
    fn hook_shell_join() {
        hook_outside("mkdir OUT/a ; touch OUT/file", true);
        hook_outside("mkdir OUT/a || touch OUT/file", true);
        hook_outside("mkdir OUT/a && chmod 600 local", true);
    }

    // hc-out-i, hc-out-j
    #[test]
    fn hook_shell_options() {
        hook_outside("cp -r file OUT/copy", true);
        hook_outside("mv -f file OUT/moved", true);
        hook_outside("cp -r OUT/d OUT/d2", true);
        hook_outside("mv -f OUT/a OUT/b", true);
    }

    // hc-out-k, hc-in-d
    #[test]
    fn hook_shell_glob() {
        hook_outside("touch OUT/*", true);
        hook_outside("touch OUT/*.txt", true);
        hook_outside("ls *.txt", true);
        hook_outside("cat OUT/*.txt", false);
    }

    #[test]
    fn hook_shell_pattern_no_grant() {
        for command in [
            "cat *.txt",
            "chmod 600 *.txt",
            "rm *.txt",
            "rmdir sub/*",
            "cp sub/* dest",
            "mv sub/* dest",
            "mkdir sub/*",
            "echo hi > *.txt",
            "cat file 2> *.txt",
            "rm -f *.txt",
            "echo -n > *.txt",
        ] {
            hook_no_grant(command);
        }
    }

    // hc-out-l
    #[test]
    fn hook_shell_append() {
        hook_outside("echo hb >> OUT/file", true);
    }

    // hc-out-m, hc-in-g
    #[test]
    fn hook_shell_stderr() {
        hook_outside("echo a > OUT/one 2> OUT/two", true);
        hook_outside("echo one 2>&1", true);
    }

    // hc-out-o
    #[test]
    fn hook_shell_backslashes() {
        hook_outside("touch 'BACK\\file'", true);
    }

    // hc-in-b
    #[test]
    fn hook_shell_group() {
        hook_outside("(echo one)", true);
    }

    // hc-in-c, hc-in-f
    #[test]
    fn hook_shell_inside() {
        hook_outside("cat notes.txt >> log.txt", true);
        hook_outside("mkdir -v sub", true);
    }

    #[test]
    fn hook_shell_rejects_second_redirect() {
        hook_outside("echo hb > OUT/a > OUT/b", false);
    }

    #[test]
    fn hook_shell_rejects_unc() {
        hook_outside("touch //server/share/file", false);
    }

    #[test]
    fn hook_shell_rejects_drive_relative() {
        hook_outside("touch D:relative", false);
    }

    #[test]
    fn hook_shell_rejects_cd() {
        hook_outside("cd OUT && touch file", false);
    }

    #[test]
    fn hook_shell_rejects_here_document() {
        hook_outside("cat <<'EOF' > OUT/file\nhello\nEOF", false);
    }

    #[test]
    fn hook_shell_roots() {
        let drive = std::env::current_dir().unwrap();
        let drive = drive
            .ancestors()
            .last()
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        hook_no_grant(&format!("rm -rf {drive}"));
        for command in [
            "rm -rf BASE/project",
            "rm -rf BASE/users/home",
            "rm -rf BASE/users",
            "rm -rf .",
            "mv . BASE/outside",
            "mv . ../x",
            "rm -rf BASE/outside .",
            "rmdir BASE/extra",
            "cp BASE/extra/dir file",
            "rm -rf alias",
            "rm -rf /",
        ] {
            hook_no_grant(command);
        }
    }

    /// fixtures/authorization/default-mode-workspace-removal-print.json and
    /// extensions/pretooluse-allow-workspace-removal-print.json: the same refusal without a hook
    /// and after a hook's allow, also in dontAsk and bypassPermissions.
    #[test]
    fn dangerous_removal_with_and_without_a_hook() {
        assert_eq!(DANGEROUS_REMOVAL_PROSE.chars().count(), 221);
        let base = std::env::current_dir().unwrap();
        let root = base.join("outer").join("ws");
        let places = Places {
            working: vec![root.clone()],
            home: None,
        };
        for (command, path) in [
            ("rm -rf .", &root),
            ("rm -rf ../ws", &root),
            ("rm -rf ..", &base.join("outer")),
        ] {
            let call = hook_command(command);
            let text = format!(
                "Dangerous rm operation detected: '{}'\n\n{DANGEROUS_REMOVAL_PROSE}",
                path.display()
            );
            let refused = Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied);
            for mode in [Mode::Default, Mode::DontAsk, Mode::BypassPermissions] {
                let mut memory = Memory {
                    folders: places.working.clone(),
                    ..Memory::default()
                };
                let mut policy = Policy::default();
                policy.mode = mode;
                let mut actions = Actions::new(policy, places.clone(), &mut memory);
                assert_eq!(actions.check(&call), refused, "{command} {mode:?}");
                assert!(actions.dangerous_removal);
                assert_eq!(
                    actions.check_with_rule(&call, true),
                    refused,
                    "{command} {mode:?}"
                );
            }
        }
    }

    #[test]
    fn hook_shell_wrapped_tree_root_no_grant() {
        for command in [
            "env rm -rf .",
            "command rm -rf .",
            "nice mv . BASE/outside",
            "env rm alias",
            "command rm BASE/users",
            "nice mv BASE/users/home dest",
            "env rmdir BASE/extra/dir",
            "echo -n && env rm -rf .",
        ] {
            hook_no_grant(command);
        }
    }

    #[test]
    fn hook_shell_wildcard_root_no_grant() {
        hook_no_grant("rm -r .");
        hook_no_grant("rm -f .");
        hook_no_grant("sh -c 'rm -rf BASE/users'");
        hook_no_grant("eval 'rmdir BASE/extra/dir'");
        hook_no_grant("sh -c 'rm -rf alias'");
        hook_no_grant("tar --directory=alias -xf a.tar");
        hook_no_grant("echo -n && tar --directory=protected -xf a.tar");
    }

    #[test]
    fn hook_shell_unread_protected_no_grant() {
        for command in [
            "echo -n && tee .git/config",
            "tee --output-error=warn .env",
            "sed -i s/a/b/ .ryuzi/settings.json",
            "echo -n && sed -i s/a/b/ .ryuzi/settings.json",
            "tee --output-error=warn .env > file",
            "echo -n && tee '.claude/settings.json'",
            "echo -n && tee --file=.mcp.json",
            "echo -n && tee x:.ssh/config",
            "echo -n && tee .vscode/settings.json",
            "echo -n && tee .idea",
            "other --file=.env",
            "other key=.env",
        ] {
            hook_no_grant(command);
        }
    }

    // No grant leaves the policy and the no-hook decision unchanged in both modes.
    fn hook_no_grant(command: &str) {
        hook_no_grant_with_home(command, Some("BASE/users/home"));
    }

    fn hook_no_grant_with_home(command: &str, home: Option<&str>) {
        let base = std::env::current_dir().unwrap();
        let root = base.join("project/ws");
        let places = Places {
            working: vec![root.clone(), base.join("extra/dir")],
            home: Some(base.join("users/home")),
        };
        let command = command.replace("BASE", &base.to_string_lossy().replace('\\', "/"));
        let call = hook_command(&command);
        for mode in [Mode::Default, Mode::DontAsk] {
            let mut memory = Memory {
                shell_home: home.map(|s| s.replace("BASE", &base.to_string_lossy())),
                folders: places.working.clone(),
                ..Memory::default()
            };
            memory
                .links
                .push((root.join("alias"), base.join("project")));
            memory
                .links
                .push((root.join("protected"), root.join(".git/config")));
            let mut policy = Policy::default();
            policy.mode = mode;
            let mut actions = Actions::new(policy, places.clone(), &mut memory);
            let mut snapshot = actions.judged().clone();
            let original = snapshot.policy.clone();
            assert_eq!(
                actions.allow_one_call(&mut snapshot, &call, None),
                Err(permission::HookBlock::Ordinary),
                "{command}"
            );
            assert_eq!(snapshot.policy, original);
            let hooked = actions.check_with_rule(&call, true);
            assert_eq!(hooked, actions.check(&call), "{command}");
            // A removal of the working directory or its ancestor is refused in every mode.
            assert!(
                matches!(
                    (mode, &hooked),
                    (Mode::Default, Check::Ask(_)) | (Mode::DontAsk, Check::ModeDenied(_))
                ) || matches!(&hooked, Check::Refuse(result, Report::Denied)
                    if result.content.starts_with(DANGEROUS_REMOVAL)),
                "{command} {hooked:?}"
            );
        }
    }

    #[test]
    fn hook_shell_bounds() {
        for command in [
            "rm -rf ~",
            "rm -rf $HOME/..",
            "mv -f . BASE/outside",
            "chmod 600 ../.git/config",
            "touch ~/.claude/x",
            "rm -rf BASE/project/*",
            "touch --reference=.env local",
            "touch -r.git/config local",
            "echo x 2> .env",
        ] {
            hook_no_grant(command);
        }
    }

    #[test]
    fn hook_shell_protected_operands() {
        for command in [
            "chmod 600 .git/config",
            "chmod 600 .ryuzi/settings.json",
            "tee .env",
            "tee .git/config",
            "tee protected",
            "cat -n protected",
            "echo -n && echo x > protected",
            "cat -n alias",
        ] {
            hook_no_grant(command);
        }
    }

    #[test]
    fn hook_shell_read_only() {
        for command in [
            "cat BASE/outside/.git/config",
            "ls BASE/outside/.claude",
            "echo BASE/outside/.git/config > local",
        ] {
            hook_no_grant(command);
        }
    }

    #[test]
    fn hook_shell_crossing() {
        let base = std::env::current_dir().unwrap();
        let root = base.join("ws");
        let link = root.join("hc_link.txt");
        let target = base.join("outside").join("hc_link_target.txt");
        let mut memory = Memory::default();
        memory.folders.push(root.clone());
        memory.links.push((link.clone(), target.clone()));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let shown = link.to_string_lossy().replace('\\', "/");
        for command in [
            "touch hc_link.txt".to_string(),
            format!("touch {shown}"),
            format!("touch -r{shown} local"),
            "mv -f hc_link.txt moved".to_owned(),
            "echo one 2> hc_link.txt".to_owned(),
        ] {
            let call = hook_command(&command);
            let mut actions = Actions::new(Policy::default(), places.clone(), &mut memory);
            assert!(matches!(actions.check(&call), Check::Ask(_)));
            // hc-out-p
            let text = format!("{} resolves through a symlink to {}, which is outside the allowed working directories", link.display(), target.display());
            assert_eq!(
                actions.check_with_rule(&call, true),
                Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
            );
            let mut interactive = actions.interactive();
            assert!(matches!(
                interactive.check_with_rule(&call, true),
                Check::Ask(_)
            ));
        }
    }

    #[test]
    fn hook_shell_dontask_links() {
        let base = std::env::current_dir().unwrap();
        let root = base.join("ws");
        let link = root.join("hc_link.txt");
        let target = base.join("outside");
        let mut memory = Memory::default();
        memory.folders.push(root.clone());
        memory.links.push((link.clone(), target.clone()));
        memory
            .links
            .push((base.join("incoming"), root.join("file")));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let mut policy = Policy::default();
        policy.mode = Mode::DontAsk;
        let mut actions = Actions::new(policy, places, &mut memory);
        // An outgoing link gets no grant and the hc-out-p refusal.
        let call = hook_command("touch hc_link.txt");
        let text = format!(
            "{} resolves through a symlink to {}, which is outside the allowed working directories",
            link.display(),
            target.display()
        );
        assert!(matches!(actions.check(&call), Check::ModeDenied(_)));
        assert_eq!(
            actions.check_with_rule(&call, true),
            Check::Refuse(ToolResult::not_run(&call.id, text), Report::Denied)
        );
        // The wildcard checks the incoming link's spelling and still denies it.
        let incoming = base.join("incoming").to_string_lossy().replace('\\', "/");
        let call = hook_command(&format!("touch {incoming}"));
        let mut snapshot = actions.judged().clone();
        assert_eq!(actions.allow_one_call(&mut snapshot, &call, None), Ok(()));
        assert!(matches!(
            actions.check_with_rule(&call, true),
            Check::ModeDenied(_)
        ));
    }

    #[test]
    fn hook_shell_incoming() {
        let base = std::env::current_dir().unwrap();
        let root = base.join("ws");
        let mut memory = Memory::default();
        memory.folders.push(root.clone());
        memory
            .links
            .push((base.join("incoming"), root.join("file")));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let incoming = base.join("incoming").to_string_lossy().replace('\\', "/");
        for name in ["touch", "cat", "ls", "chmod 600"] {
            let call = hook_command(&format!("{name} {incoming}"));
            assert!(
                matches!(actions.check_with_rule(&call, true), Check::Ask(_)),
                "{name}"
            );
        }
    }

    fn hook_file_blocked(link: &Path, target: &Path, names: &[&str]) {
        let mut memory = Memory::default();
        memory.links.push((link.to_owned(), target.to_owned()));
        let root = std::env::current_dir().unwrap().join("ws");
        memory.folders.push(root.clone());
        let places = Places {
            working: vec![root],
            home: None,
        };
        let actions = Actions::new(Policy::default(), places, &mut memory);
        for name in names {
            let mut snapshot = actions.judged().clone();
            let tool = call("f", name, "{}");
            assert_eq!(
                actions.allow_one_call(&mut snapshot, &tool, Some(link)),
                Err(permission::HookBlock::Ordinary),
                "{name}"
            );
            assert_eq!(snapshot.policy, Policy::default());
        }
    }

    #[test]
    fn hook_file_crossing() {
        let base = std::env::current_dir().unwrap();
        let inside = base.join("ws/file");
        let outside = base.join("outside/file");
        let names = ["Write", "Edit", "NotebookEdit", "Read"];
        hook_file_blocked(&inside, &outside, &names);
        hook_file_blocked(&outside, &inside, &names);

        // A direct spelling can also name the target of a linked Workspace.
        let mut memory = Memory::default();
        let root = base.join("ws");
        let target = base.join("real");
        memory.folders.push(target.clone());
        memory.links.push((root.clone(), target.clone()));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let actions = Actions::new(Policy::default(), places, &mut memory);
        let mut snapshot = actions.judged().clone();
        let tool = call("f", "Write", "{}");
        assert_eq!(
            actions.allow_one_call(&mut snapshot, &tool, Some(&target.join("file"))),
            Err(permission::HookBlock::Ordinary)
        );
    }

    #[test]
    fn hook_file_exception() {
        let root = std::env::current_dir().unwrap().join("ws");
        hook_file_blocked(&root.join("file"), &root.join(".env"), &["Write"]);
        hook_file_blocked(&root.join(".env"), &root.join(".ssh/config"), &["Write"]);
        hook_file_blocked(&root.join(".ssh/config"), &root.join("file"), &["Write"]);
    }

    #[test]
    fn hook_protected_interactive() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        for path in [".ryuzi/settings.json", ".git/config"] {
            let input = serde_json::json!({"file_path":path,"content":"test"});
            for call in [
                hook_command(&format!("touch {path}")),
                call("w", "Write", &input.to_string()),
            ] {
                let snapshot = actions.judged().clone();
                let plain = actions.check_snapshot(&call, false, snapshot.clone(), "");
                assert!(matches!(plain, Check::Ask(_)), "{plain:?}");
                assert_eq!(actions.check_snapshot(&call, true, snapshot, ""), plain);
            }
        }
    }

    #[test]
    fn hook_shell_protected_link() {
        let root = std::env::current_dir().unwrap();
        let outside = root.parent().unwrap().join("outside");
        let mut memory = Memory::default();
        memory.folders.extend([root.clone(), outside.clone()]);
        memory
            .links
            .push((outside.join("file"), root.join(".git/config")));
        let places = Places {
            working: vec![root],
            home: None,
        };
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let dir = outside.to_string_lossy().replace('\\', "/");
        // With an unmeasured option the ordinary target check still follows the link.
        let call = hook_command(&format!("touch -c {dir}/file"));
        assert!(matches!(
            actions.check_with_rule(&call, true),
            Check::Ask(_)
        ));

        // The measured grammar also checks the implicit destination of cp and mv.
        for command in [
            format!("touch {dir}/file"),
            format!("cp file {dir}"),
            format!("mv file {dir}"),
            format!("echo x > {dir}/file"),
            format!("echo {dir}/file > {dir}/file"),
        ] {
            assert!(
                matches!(
                    actions.check_with_rule(&hook_command(&command), true),
                    Check::Refuse(_, Report::Denied)
                ),
                "{command}"
            );
        }
    }

    #[test]
    fn hook_shell_failed_resolution() {
        let root = std::env::current_dir().unwrap();
        let file = root.parent().unwrap().join("outside/file");
        let mut memory = Memory::default();
        memory.folders.push(root.clone());
        memory.unreadable = Some(file.clone());
        let places = Places {
            working: vec![root],
            home: None,
        };
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let command = format!("touch {}", file.to_string_lossy().replace('\\', "/"));
        assert!(!matches!(
            actions.check_with_rule(&hook_command(&command), true),
            Check::Run(_)
        ));
    }

    #[test]
    fn hook_mode_change_before_dispatch() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let shared = actions.judgement();
        let mut replies = [
            reply(
                vec![Content::ToolUse(hook_command("mkdir marker"))],
                "tool_use",
            ),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |step, _| assert!(!matches!(step, Step::Running(_))),
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, mode, _| {
                assert_eq!(mode, Mode::Default);
                judged(&shared).cycle_to(Mode::Plan);
                Some(hooks::ToolHooks {
                    before: Some(Verdict::Allow(None)),
                    ..Default::default()
                })
            },
        )
        .unwrap();
        assert_eq!(turn.denials.len(), 1);
        assert!(memory.commands.is_empty());
    }

    /// The hooks come before the decision: a deny rule the user adds while a hook runs refuses
    /// the call, as it refuses a call that no hook matched.
    #[test]
    fn hook_rule_change_before_decision() {
        use crate::domain::permission::Kind;
        let launch = Launch {
            allow: vec![Rule::parse("Bash(mkdir *)").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let shared = actions.judgement();
        let mut replies = [
            reply(
                vec![Content::ToolUse(hook_command("mkdir marker"))],
                "tool_use",
            ),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut reports = Vec::new();
        run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| Answer::Unanswerable,
            &mut |step, _| match step {
                Step::Running(_) => panic!("the call runs"),
                Step::Answered(_, _, report) => reports.push(report.clone()),
                _ => {}
            },
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| {
                let denied = Rule::parse("Bash(mkdir *)").unwrap();
                judged(&shared)
                    .policy
                    .add(Kind::Deny, denied, Source::Session);
                Some(hooks::ToolHooks {
                    before: Some(Verdict::Pass),
                    ..Default::default()
                })
            },
        )
        .unwrap();
        assert_eq!(reports, [Report::Denied]);
        assert!(memory.commands.is_empty());
    }

    #[test]
    fn hook_plan_allow() {
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let (commands, _, report, _) = hook_bash(policy, "mkdir marker", Verdict::Allow(None));
        assert!(commands.is_empty(), "{commands:?}");
        assert_eq!(report, Report::Denied);
    }

    #[test]
    fn hook_plan_update() {
        let mut policy = Policy::default();
        policy.mode = Mode::Plan;
        let update = Verdict::Allow(Some(serde_json::json!({"command":"mkdir marker2"})));
        let (commands, effective, report, _) = hook_bash(policy, "mkdir marker", update);
        assert_eq!(effective.text("command"), Some("mkdir marker"));
        assert!(commands.is_empty());
        assert_eq!(report, Report::Denied);
    }

    #[test]
    fn hook_dont_ask_allow() {
        let mut policy = Policy::default();
        policy.mode = Mode::DontAsk;
        let (commands, _, report, _) = hook_bash(policy, "mkdir marker", Verdict::Allow(None));
        assert_eq!(commands, ["mkdir marker"]);
        assert!(matches!(
            report,
            Report::Ran {
                grant: Grant::Rule(Source::Session),
                ..
            }
        ));
    }

    #[test]
    fn hook_pass_redirection() {
        // user-tool-hook-inputs-and-matchers-print.json, hk-pre-allow.
        let command = "echo one > pre_allow_marker.txt";
        let (_, _, report, meta) = hook_bash(Policy::default(), command, Verdict::Pass);
        assert_eq!(report, Report::Denied);
        assert!(matches!(meta, Meta::Ordinary));
    }

    #[test]
    fn hook_pass_deny_rules() {
        for rule in ["Write(pre_allow_marker.txt)", "Bash(echo *)"] {
            let mut policy = Policy::default();
            policy.add(
                permission::Kind::Deny,
                Rule::parse(rule).unwrap(),
                Source::User,
            );
            let (_, _, report, meta) =
                hook_bash(policy, "echo one > pre_allow_marker.txt", Verdict::Pass);
            assert!(matches!(
                report,
                Report::Denied | Report::RedirectionDenied(Source::User)
            ));
            assert!(
                matches!(meta, Meta::DeniedByRule { notify: true }),
                "{rule}"
            );
        }
    }

    #[test]
    fn hook_pass_mode_refusal() {
        let mut policy = Policy::default();
        policy.mode = Mode::DontAsk;
        let (_, _, report, meta) = hook_bash(policy, "mkdir marker", Verdict::Pass);
        assert_eq!(report, Report::Denied);
        assert!(matches!(meta, Meta::Ordinary));
    }

    /// What the loop hands the journal with one Bash call's result: the recorded cause of its
    /// refusal, or `None` for the plain record, and the question nobody could answer, if any.
    fn journaled(
        policy: Policy,
        command: &str,
        verdict: Option<Verdict>,
    ) -> (Report, Option<Refused>, Option<Ask>) {
        let mut memory = Memory::default();
        let mut actions = Actions::new(policy, places(), &mut memory);
        let mut replies = [
            reply(vec![Content::ToolUse(hook_command(command))], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut verdict = verdict;
        let (mut asked, mut answered, mut recorded) = (None, None, Vec::new());
        run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, inquiry| {
                if let Inquiry::Permission(question) = inquiry {
                    asked = Some(question.ask.clone());
                }
                Answer::Unanswerable
            },
            &mut |step, _| {
                if let Step::Answered(_, _, report) = step {
                    answered = Some(report.clone());
                }
            },
            &Cancel::default(),
            &mut |message, detail| {
                if let Message::UserBlocks(blocks) = message {
                    if matches!(blocks.first(), Some(Content::ToolResult(_))) {
                        recorded.push(match detail {
                            Some(RecordDetail::Tool(ToolRecord::Refused(refused))) => Some(refused),
                            Some(RecordDetail::Report(_)) => None,
                            _ => panic!("another record for {command}"),
                        });
                    }
                }
                Ok(())
            },
            &mut |_, _, _| {
                let before = Some(verdict.take()?);
                Some(hooks::ToolHooks {
                    before,
                    ..Default::default()
                })
            },
        )
        .unwrap();
        assert_eq!(recorded.len(), 1, "{command}");
        (answered.unwrap(), recorded[0], asked)
    }

    /// The journal's decision members come from the cause the loop refused the call for, and
    /// only for the refusals a recording shows (session::Refused). The others are handed to the
    /// journal as before, as a plain report.
    #[test]
    fn refusals_the_journal_records() {
        let path = |ask: &Option<Ask>| matches!(ask, Some(Ask::ShellPath { .. }));
        // bash-no-hook-baseline-print.json hc-nohook-f, subagent-bash-permissions-print.json pm-base.
        let refused_for = |refused| (Report::Denied, Some(refused));
        let (report, refused, ask) = journaled(Policy::default(), "mkdir marker", None);
        assert_eq!((report, refused), refused_for(Refused::Unanswered));
        assert!(path(&ask), "{ask:?}");
        // pretooluse-allow-reach-print.json ha-plan: plan mode sets the hook's allow aside.
        let mut plan = Policy::default();
        plan.mode = Mode::Plan;
        let allow = Some(Verdict::Allow(None));
        let (report, refused, ask) = journaled(plan, "mkdir marker", allow);
        assert_eq!((report, refused), refused_for(Refused::Unanswered));
        assert!(path(&ask), "{ask:?}");
        // user-tool-hook-inputs-and-matchers-print.json hk-pre-block and hk-pre-json-deny.
        let block = Some(Verdict::Block("PRE_BLOCK_GAMMA".into()));
        let (report, refused, ask) = journaled(Policy::default(), "echo one", block);
        assert_eq!((report, refused), refused_for(Refused::HookBlocked));
        assert_eq!(ask, None);
        // pretooluse-allow-reach-print.json ha-two-hooks-b.
        let hook_ask = Some(Verdict::Ask("HA_ASK".into()));
        let (report, refused, ask) = journaled(Policy::default(), "mkdir marker", hook_ask);
        assert_eq!((report, refused), refused_for(Refused::HookAsked));
        assert_eq!(ask, None);
        // Kinds no recording shows keep the plain record: dontAsk, a deny rule, and a command
        // no rule allows (hk-pre-allow's redirection, which Ryuzi asks about as a command).
        let mut dont_ask = Policy::default();
        dont_ask.mode = Mode::DontAsk;
        let mut deny = Policy::default();
        deny.add(
            permission::Kind::Deny,
            Rule::parse("Bash(mkdir *)").unwrap(),
            Source::User,
        );
        for (policy, command, verdict) in [
            (dont_ask, "mkdir marker", None),
            (deny, "mkdir marker", None),
            (
                Policy::default(),
                "echo one > pre_allow_marker.txt",
                Some(Verdict::Pass),
            ),
        ] {
            let (report, refused, ask) = journaled(policy, command, verdict);
            assert_eq!((report, refused), (Report::Denied, None), "{command}");
            assert!(!path(&ask), "{command}: {ask:?}");
        }
    }

    #[test]
    fn hook_skill_tools() {
        use crate::domain::command::{Origin, PromptFile};
        let skills = ["plain", "declared"].map(|name| Command {
            name: name.into(),
            description: name.into(),
            aliases: vec![],
            hint: None,
            origin: Origin::User,
            fullscreen_only: false,
            file: Some(PromptFile {
                path: name.into(),
                skill: true,
                user_invocable: true,
                model_invocable: true,
            }),
        });
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).with_skills(
            Catalog::new(skills.into(), vec![], false),
            |command, _| {
                Ok(SkillPrompt {
                    body: "instructions".into(),
                    declares_tools: command.name == "declared",
                })
            },
            |_, _| panic!("searched"),
        );
        let plain = call("p", "Skill", r#"{"skill":"plain"}"#);
        let declared = call("d", "Skill", r#"{"skill":"declared"}"#);
        assert_eq!(
            actions.check_with_rule(&plain, true),
            Check::Run(Grant::Workspace)
        );
        let question = actions.check(&declared);
        assert!(matches!(
            question,
            Check::Ask(Question {
                ask: Ask::Skill {
                    declares_tools: true,
                    ..
                },
                ..
            })
        ));
        assert_eq!(actions.check_with_rule(&declared, true), question);
    }

    #[test]
    #[cfg(windows)]
    fn interactive_bypass_limits_also_apply_in_the_agent_runner() {
        let rules = SourceSettings {
            deny: vec![
                Rule::parse("Bash(mkdir denied)").unwrap(),
                Rule::parse("Read(.ryuzi/**)").unwrap(),
            ],
            ask: vec![Rule::parse("Bash(mkdir ask)").unwrap()],
            ..Default::default()
        };
        let launch = Launch {
            skip: true,
            bypass_confirmed: true,
            ..Default::default()
        };
        let policy = Policy::new(&launch, &[(Source::User, &rules)], true);
        let mut memory = Memory::default();
        let mut actions = Actions::new(policy, places(), &mut memory).interactive();
        actions.enable_agents(&Default::default(), Vec::new(), None);
        let agent = call(
            "a",
            "Agent",
            r#"{"description":"Check","prompt":"Check","run_in_background":false}"#,
        );
        assert!(actions.offered().contains(&agent::SPEC));
        let write = call(
            "w",
            "Write",
            r#"{"file_path":".ryuzi/settings.json","content":"{}"}"#,
        );
        for (tool, expected) in [
            (hook_command("mkdir marker"), ""),
            (hook_command("mkdir denied"), "has been denied"),
            (hook_command("mkdir ask"), "haven't granted it yet"),
            (write, "Read deny rule"),
            (hook_command("rm -rf ."), "Dangerous rm operation detected"),
        ] {
            match actions.check(&tool) {
                Check::Run(Grant::Mode) => assert!(expected.is_empty()),
                Check::Ask(q) => {
                    assert_eq!(q.ask, Ask::Rule);
                    assert_eq!(expected, "haven't granted it yet");
                }
                Check::Refuse(result, Report::Denied) => {
                    assert!(!expected.is_empty() && result.content.contains(expected));
                }
                other => panic!("{other:?}"),
            }
            let mut replies = [
                reply(vec![Content::ToolUse(tool.clone())], "tool_use"),
                reply(vec![Content::Text("Done".into())], "end_turn"),
            ]
            .into_iter();
            let mut answered = Vec::new();
            agent::run(
                &mut actions,
                &agent,
                Grant::Mode,
                &mut |request| {
                    let TurnRequest::Isolated(request, Some(_), false) = request else {
                        panic!()
                    };
                    answered = request.messages;
                    Ok(replies.next().unwrap())
                },
                &Cancel::default(),
                &mut Vec::new(),
                &mut |_, _, _| None,
            )
            .unwrap();
            let Some(Message::UserBlocks(blocks)) = answered.last() else {
                panic!("{answered:?}")
            };
            let Content::ToolResult(result) = &blocks[0] else {
                panic!("{blocks:?}")
            };
            assert_eq!(result.tool_use_id, tool.id);
            assert!(result.content.contains(expected), "{result:?}");
        }
        assert_eq!(memory.commands, ["mkdir marker"]);
        assert!(memory.files.is_empty());
    }

    #[test]
    #[cfg(windows)]
    fn agent_cannot_overwrite_a_file_changed_since_the_parent_read_it() {
        let mut memory = Memory::default();
        let path = Path::new(r"D:\p\ws\note.txt");
        memory.files.insert(path.into(), b"changed".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        actions.set_shell_mode(Mode::AcceptEdits);
        actions.read.remember(path, b"original", true);
        let write = call(
            "w",
            "Write",
            r#"{"file_path":"note.txt","content":"replacement"}"#,
        );
        let Check::Refuse(expected, _) = actions.check(&write) else {
            panic!("main Write must be refused");
        };
        assert!(expected.content.contains(CHANGED_SINCE_READ));
        let mut replies = [
            reply(vec![Content::ToolUse(write)], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let mut answered = Vec::new();
        agent::run(
            &mut actions,
            &call(
                "a",
                "Agent",
                r#"{"description":"Write","prompt":"Write","run_in_background":false}"#,
            ),
            Grant::Mode,
            &mut |request| {
                let TurnRequest::Isolated(request, Some(_), false) = request else {
                    panic!()
                };
                answered = request.messages;
                Ok(replies.next().unwrap())
            },
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert_eq!(
            answered[2],
            Message::UserBlocks(vec![Content::ToolResult(expected)])
        );
        assert_eq!(memory.files[path], b"changed");
    }

    fn launch(id: &str) -> ToolUse {
        call(id, "Agent", r#"{"description":"Look","prompt":"Look."}"#)
    }

    /// A sub-agent launched in the background is a task of the main conversation that TaskStop
    /// does not reach: its ID is not found, and the launch stays queued.
    #[test]
    fn task_stop_does_not_reach_a_launched_sub_agent() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        start_background(&mut actions, 1);
        let (result, report) = agent::run(
            &mut actions,
            &launch("a"),
            Grant::Mode,
            &mut |_| panic!("a launch sends nothing"),
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert!(matches!(report, Report::Ran { shell: None, .. }));
        assert_eq!(result.outcome, Outcome::Ran(None), "no is_error member");
        let began = actions.began("a").unwrap();
        let id = began.task.id.clone();
        assert_eq!(
            result.content.lines().take(2).collect::<Vec<_>>(),
            [
                "Async agent launched successfully.",
                &format!("agentId: {id}")
            ]
        );
        assert_eq!(began.task.file, PathBuf::from(format!(r"D:\t\{id}.output")));
        assert_eq!(
            (began.call.as_str(), began.shell.description.as_str()),
            ("a", "Look")
        );
        let launched = began.launched.unwrap();
        assert_eq!(
            (launched.kind.as_str(), launched.prompt.as_str()),
            ("general-purpose", "Look.")
        );
        assert_eq!(launched.end, None);
        let running: Vec<_> = began.running.iter().map(|task| task.id.as_str()).collect();
        assert_eq!(running, ["b1", id.as_str()]);
        assert!(!actions.awaits_agent_turn());

        let stop = task_stop(&format!(r#"{{"task_id":"{id}"}}"#));
        let not_found = format!("No task found with ID: {id}");
        assert_eq!(actions.check(&stop), refused_with(&not_found));
        let (result, report, stopped) = actions.run_stop(&stop, Grant::Mode);
        assert_eq!(
            result.content,
            format!("<tool_use_error>{not_found}</tool_use_error>")
        );
        assert_eq!((report, stopped.is_none()), (Report::Refused, true));
        assert!(actions.effects.stops.is_empty(), "nothing was stopped");
        assert_eq!(actions.agents.queued.len(), 1);
        assert_eq!(actions.agents.stats.launched, 1);
    }

    /// A sub-agent whose output file cannot be created is not launched: its call answers with
    /// an error that names the failure, nothing is queued, and the call counts as failed.
    #[test]
    fn a_sub_agent_without_an_output_file_is_not_launched() {
        let mut memory = Memory {
            no_output: true,
            ..Memory::default()
        };
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        let (result, report) = agent::run(
            &mut actions,
            &launch("a"),
            Grant::Mode,
            &mut |_| panic!("nothing is sent"),
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert_eq!(report, Report::Refused);
        assert_eq!(
            result,
            ToolResult::not_run(
                "a",
                "The sub-agent could not be launched: Access is denied."
            )
        );
        assert!(actions.began("a").is_none());
        assert!(actions.agents.queued.is_empty());
        assert!(!actions.running());
        let stats = &actions.agents.stats;
        assert_eq!((stats.unset, stats.launched, stats.failed), (1, 0, 1));
        assert_eq!(stats.completed, 0);
    }

    /// The end of a sub-agent launched in the background is not carried by a request of a Turn
    /// that runs, the Turn of another notification among them: it waits for a Turn of its own,
    /// behind which a command's end that came meanwhile is still carried.
    #[test]
    fn a_launched_sub_agents_end_waits_for_a_turn_of_its_own() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.enable_agents(&Default::default(), Vec::new(), None);
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(launch("a1"))], "tool_use"),
        ];
        super::run_turn(
            &mut actions,
            &[Message::User("Go.".into())],
            &mut |request| match request {
                TurnRequest::Conversation(..) => Ok(replies.pop().unwrap()),
                _ => Ok(reply(vec![Content::Text("Found.".into())], "end_turn")),
            },
            &mut |_, _| Answer::No,
            &mut |_| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
        )
        .unwrap();
        assert!(actions.awaits_agent_turn());
        start_background(&mut actions, 1);
        actions
            .effects
            .ended
            .extend(actions.effects.running.drain(..));
        assert_eq!(actions.ended_now().len(), 1);
        let within = actions.ended_within_turn();
        let [command] = within.as_slice() else {
            panic!("{within:?}");
        };
        assert!(command.ended.launched.is_none());
        assert!(actions.awaits_agent_turn());
        assert_eq!(actions.ended_within_turn(), []);
        let told = notifications(&mut actions);
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].ended.call, "a1");
        assert!(!actions.running());
    }

    /// The sub-agents a Turn launched in the background run when its last reply has come, in
    /// the order they were launched, and each one's end is a notification of its own. A Turn
    /// that stopped runs none, and the next Turn starts without them.
    #[test]
    fn launched_sub_agents_run_once_their_turn_has_ended_unless_it_stopped() {
        let write = call(
            "w",
            "Write",
            r#"{"file_path":"note.txt","content":"replacement"}"#,
        );
        for stops in [false, true] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            actions.enable_agents(&Default::default(), Vec::new(), None);
            let mut calls = vec![
                Content::ToolUse(launch("a1")),
                Content::ToolUse(launch("a2")),
            ];
            if stops {
                calls.push(Content::ToolUse(write.clone()));
            }
            let mut replies = vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::Text("Next.".into())], "end_turn"),
                reply(calls, "tool_use"),
            ];
            let sent = std::cell::RefCell::new(Vec::new());
            let steps = std::cell::RefCell::new(Vec::new());
            let mut send = |request: TurnRequest<'_>| match request {
                TurnRequest::Conversation(..) => {
                    sent.borrow_mut().push("main".to_owned());
                    Ok(replies.pop().unwrap())
                }
                TurnRequest::Isolated(request, Some(_), true) => {
                    assert_eq!(request.messages, [Message::User("Look.".into())]);
                    let n = sent.borrow().len();
                    sent.borrow_mut().push(format!("sub-agent {n}"));
                    Ok(reply(
                        vec![Content::Text(format!("Found {n}."))],
                        "end_turn",
                    ))
                }
                _ => panic!("no other request"),
            };
            let mut observe = |step: Step<'_>| match step {
                Step::Began(began) => steps.borrow_mut().push(format!("began {}", began.call)),
                Step::Answered(call, ..) => {
                    steps.borrow_mut().push(format!("answered {}", call.id))
                }
                Step::Ended(ended) => {
                    (steps.borrow_mut()).push(format!("ended {}", ended.ended.call))
                }
                _ => {}
            };
            let turn = super::run_turn(
                &mut actions,
                &[Message::User("Go.".into())],
                &mut send,
                &mut |_, _| Answer::No,
                &mut observe,
                &Cancel::default(),
                &mut |_, _| Ok(()),
            )
            .unwrap();
            assert_eq!(turn.stopped, stops);
            assert_eq!(actions.agents.stats.launched, 2);
            if stops {
                assert_eq!(*sent.borrow(), ["main"]);
                assert_eq!(notifications(&mut actions), []);
                super::run_turn(
                    &mut actions,
                    &[Message::User("Again.".into())],
                    &mut send,
                    &mut |_, _| Answer::No,
                    &mut observe,
                    &Cancel::default(),
                    &mut |_, _| Ok(()),
                )
                .unwrap();
                assert_eq!(*sent.borrow(), ["main", "main"]);
                assert!(actions.agents.queued.is_empty());
                assert!(!actions.running());
                assert_eq!(actions.agents.stats.completed, 0);
                continue;
            }
            assert_eq!(turn.reply.text, "Next.");
            assert_eq!(
                *sent.borrow(),
                ["main", "main", "sub-agent 2", "sub-agent 3"]
            );
            assert_eq!(
                *steps.borrow(),
                [
                    "began a1",
                    "answered a1",
                    "began a2",
                    "answered a2",
                    "ended a1",
                    "ended a2"
                ]
            );
            assert!(actions.agents.queued.is_empty());
            assert!(actions.running() && actions.awaits_agent_turn());
            let told = notifications(&mut actions);
            assert!(!actions.running() && !actions.awaits_agent_turn());
            assert_eq!(told.len(), 2);
            for (n, told) in told.iter().enumerate() {
                assert_eq!((told.told, told.code, told.agent), (Told::Ended, 0, false));
                assert_eq!(told.summary, "Agent \"Look\" finished");
                assert_eq!(told.prompt, bash::notification(&told.notice));
                assert_eq!(told.ended.call, format!("a{}", n + 1));
                let end = told.ended.launched.as_ref().unwrap().end.clone();
                let report = end.unwrap().unwrap();
                assert_eq!(report.text, format!("Found {}.", n + 2));
                assert_eq!((report.tokens, report.tool_uses), (17, 0));
                assert!(told.notice.contains(&format!(
                    "<task-id>{}</task-id>\n<tool-use-id>a{}</tool-use-id>",
                    told.ended.task.id,
                    n + 1
                )));
                assert!(told
                    .notice
                    .contains(&format!("<result>Found {}.</result>", n + 2)));
            }
            let still: Vec<_> = (told[0].ended.running.iter())
                .map(|task| task.id.as_str())
                .collect();
            assert_eq!(still, [told[1].ended.task.id.as_str()]);
            assert!(told[1].ended.running.is_empty());
            assert_eq!(actions.agents.stats.completed, 2);
        }
    }

    #[test]
    fn unavailable_skill_is_refused_before_lookup() {
        for (interactive, deny) in [(true, true), (false, true), (false, false)] {
            let mut launch = Launch::default();
            if deny {
                launch.deny = Rule::list("Skill");
            }
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
            if interactive {
                actions = actions.interactive();
            }
            if deny {
                actions = actions.with_skills(
                    Catalog::default(),
                    |_, _| panic!("expanded"),
                    |_, _| panic!("searched"),
                );
            }
            assert!(!actions.offered().iter().any(|t| t.name == "Skill"));
            let call = call("load", "Skill", r#"{"skill":"missing"}"#);
            let Check::Refuse(result, Report::Refused) = actions.check(&call) else {
                panic!("expected the ordinary unavailable tool refusal");
            };
            assert_eq!(result.outcome, Outcome::NotRun);
            assert!(result.content.contains("No such tool available: Skill"));
        }
    }

    /// Deferred as in fixtures/context/tool-search-select-print.json. Input checks follow case 1 of
    /// fixtures/authorization/notebook-edit-print.json.
    #[test]
    fn notebook_edit_is_deferred_and_checks_its_input() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert!(!actions.offered().iter().any(|t| t.name == "NotebookEdit"));
        for input in [
            r#"{"cell_id":"c1","new_source":"x"}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":1}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","edit_mode":"move"}"#,
        ] {
            let edit = call("t1", "NotebookEdit", input);
            assert!(
                matches!(actions.check(&edit), Check::Refuse(result, Report::Refused)
                if result.content.contains("InputValidationError"))
            );
        }
    }

    #[test]
    fn unavailable_mcp_skips_hooks() {
        struct Refused;
        impl mcp::Mcp for Refused {
            fn servers(&self) -> &[mcp::Server] {
                &[]
            }
            fn refused_server(&self, tool: &str) -> Option<String> {
                (tool == "mcp__peer__echo").then(|| "peer".into())
            }
            fn retry_unavailable(&mut self, _: &str, _: &Cancel) -> Option<String> {
                Some("peer unavailable".into())
            }
            fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
                panic!("unexpected call")
            }
        }
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).with_mcp(Refused);
        let tool = call("a", "mcp__peer__echo", "{}");
        let mut replies = [
            reply(vec![Content::ToolUse(tool)], "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_with_hooks(
            &mut actions,
            &[],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!(),
            &mut |_, _| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| panic!("unexpected hook"),
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!()
        };
        let Content::ToolResult(result) = &blocks[0] else {
            panic!()
        };
        assert_eq!(
            result.content,
            "<tool_use_error>Error: No such tool available: mcp__peer__echo. peer unavailable</tool_use_error>"
        );
        assert!(turn.denials.is_empty());
    }

    #[test]
    fn mcp_rejects_non_text_blocks_and_keeps_calling() {
        use serde_json::json;
        struct Fake(mcp::Server);
        impl mcp::Mcp for Fake {
            fn servers(&self) -> &[mcp::Server] {
                std::slice::from_ref(&self.0)
            }
            fn call(
                &mut self,
                server: &str,
                tool: &str,
                call: &ToolUse,
            ) -> Result<mcp::CallResult, String> {
                assert_eq!((server, tool), ("peer", "echo"));
                assert_eq!(call.input["extra"], json!([42]));
                Ok(mcp::CallResult {
                    plain_error: false,
                    reconnected_server: None,
                    content: if call.id == "a" {
                        vec![json!({"type":"image"})]
                    } else {
                        vec![
                            json!({"type":"text","text":"one"}),
                            json!({"type":"text","text":"two"}),
                        ]
                    },
                    is_error: false,
                })
            }
        }
        let fake = Fake(mcp::Server {
            name: "peer".into(),
            source: "dynamic",
            display_name: Some("display".into()),
            instructions: Some("Echo text.".into()),
            tools: vec![mcp::Tool {
                title: None,
                name: "echo".into(),
                description: None,
                input_schema: json!({"type":"object"}),
            }],
        });
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        policy.allow(Rule::parse("mcp__peer__echo").unwrap(), Source::CliArg);
        let mut actions = Actions::new(policy, places(), &mut memory).with_mcp(fake);
        assert_eq!(actions.servers().len(), 1);
        assert_eq!(
            actions.judged().mcp_instructions,
            "MCP server peer provides this tool guidance\nEcho text."
        );
        let calls =
            ["a", "b"].map(|id| Content::ToolUse(call(id, "mcp__peer__echo", r#"{"extra":[42]}"#)));
        let mut replies = [
            reply(calls.into(), "tool_use"),
            reply(vec![Content::Text("Done".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_turn(
            &mut actions,
            &[Message::User("go".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!(),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!()
        };
        let [Content::ToolResult(a), Content::ToolResult(b)] = blocks.as_slice() else {
            panic!()
        };
        assert!(a.content.contains("image"));
        assert_eq!(a.outcome, Outcome::Ran(Some(true)));
        assert_eq!(b.content, "one\ntwo");
    }

    #[test]
    fn mcp_inventory_supplies_the_owner() {
        struct Inventory(Vec<mcp::Server>);
        impl mcp::Mcp for Inventory {
            fn servers(&self) -> &[mcp::Server] {
                &self.0
            }
            fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
                unreachable!()
            }
        }
        let server = |name: &str, tool: &str| mcp::Server {
            name: name.into(),
            source: "dynamic",
            display_name: None,
            instructions: None,
            tools: vec![mcp::Tool {
                name: tool.into(),
                title: None,
                description: None,
                input_schema: serde_json::json!({"type":"object"}),
            }],
        };
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        for text in ["mcp__a__b__*", "mcp__plugin_x_y", "mcp__plugin_z_y__*"] {
            policy.allow(Rule::parse(text).unwrap(), Source::User);
        }
        let mut skipped = server("plugin:p:q", "unused");
        skipped.tools.clear();
        policy.allow(Rule::parse("mcp__plugin_p_q__*").unwrap(), Source::User);
        let mut actions = Actions::new(policy, places(), &mut memory).with_mcp(Inventory(vec![
            server("a", "b__c"),
            server("a__b", "d"),
            server("plugin:x:y", "one"),
            server("plugin_x_y", "two"),
            server("plugin:z:y", "echo"),
            server("plugin_p_q", "echo"),
            skipped,
        ]));
        for name in [
            "mcp__plugin_x_y__one",
            "mcp__plugin_x_y__two",
            "mcp__plugin_p_q__echo",
        ] {
            let check = actions.check(&call("a", name, "{}"));
            assert!(matches!(check, Check::Ask(_)), "{name}: {check:?}");
        }
        // `mcp__a__b__*` names the server `a__b` and, as a pattern, the tools of `a` that start
        // with `b__` (measurement server-rules, case p-allow-nested-two).
        for name in ["mcp__a__b__d", "mcp__a__b__c", "mcp__plugin_z_y__echo"] {
            assert_eq!(
                actions.check(&call("a", name, "{}")),
                Check::Run(Grant::Rule(Source::User))
            );
        }
        let mut judged = actions.judged();
        let deny = Rule::parse("mcp__a").unwrap();
        judged
            .policy
            .add(permission::Kind::Deny, deny, Source::User);
        let names = judged.enabled_mcp("").map(|t| t.name).collect::<Vec<_>>();
        // A deny for server `a` removes its own tool and, by name, the tool of `a__b`.
        assert!(!names.contains(&"mcp__a__b__d"));
        assert!(!names.contains(&"mcp__a__b__c"));
        assert!(names.contains(&"mcp__plugin_z_y__echo"));
    }

    /// A server whose list changes at its first call: it then has `late` too.
    struct Changing {
        server: mcp::Server,
        added: Vec<String>,
    }

    impl mcp::Mcp for Changing {
        fn servers(&self) -> &[mcp::Server] {
            std::slice::from_ref(&self.server)
        }
        fn call(&mut self, _: &str, _: &str, _: &ToolUse) -> Result<mcp::CallResult, String> {
            if self.server.tools.len() == 1 {
                self.server.tools.push(mcp::Tool {
                    title: None,
                    name: "late".into(),
                    description: Some("Added later.".into()),
                    input_schema: serde_json::json!({"type":"object"}),
                });
                self.added.push("mcp__peer__late".into());
            }
            Ok(mcp::CallResult {
                content: vec![serde_json::json!({"type":"text","text":"ok"})],
                is_error: false,
                plain_error: false,
                reconnected_server: None,
            })
        }
        fn take_added(&mut self) -> Vec<String> {
            std::mem::take(&mut self.added)
        }
    }

    /// A Turn of `model` that calls echo, and then the guessed late and an unknown tool, with tool
    /// search as `search` says and `launch` as the Model the Session was launched with. Returns
    /// the announcements and each call's result, in order.
    fn list_change_turn(launch: &str, model: &str, search: bool) -> (Vec<String>, Vec<String>) {
        let changing = Changing {
            server: mcp::Server {
                name: "peer".into(),
                source: "dynamic",
                display_name: Some("peer".into()),
                instructions: None,
                tools: vec![mcp::Tool {
                    title: None,
                    name: "echo".into(),
                    description: None,
                    input_schema: serde_json::json!({"type":"object"}),
                }],
            },
            added: Vec::new(),
        };
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        // The server rule must cover tools added later as well as the initial list.
        policy.allow(Rule::parse("mcp__peer").unwrap(), Source::CliArg);
        let search = move |_: &str| (!search).then(|| "false".to_owned());
        let mut actions = Actions::new(policy, places(), &mut memory)
            .with_tool_search(search)
            .with_mcp(changing);
        actions.set_task_tools(Some(launch), |_| None);
        let mut replies = [
            reply_for(
                model,
                vec![Content::ToolUse(call("a", "mcp__peer__echo", "{}"))],
                "tool_use",
            ),
            reply_for(
                model,
                vec![
                    Content::ToolUse(call("b", "mcp__peer__late", "{}")),
                    Content::ToolUse(call("c", "mcp__peer__nope", "{}")),
                ],
                "tool_use",
            ),
            reply_for(model, vec![Content::Text("Done.".into())], "end_turn"),
        ]
        .into_iter();
        let turn = run_turn(
            &mut actions,
            &[Message::User("go".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!("unexpected permission question"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let mut announcements = Vec::new();
        let mut results = Vec::new();
        for message in &turn.messages {
            match message {
                Message::System(text) => announcements.push(text.clone()),
                Message::UserBlocks(blocks) => {
                    results.extend(blocks.iter().filter_map(|block| match block {
                        Content::ToolResult(result) => Some(result.content.clone()),
                        _ => None,
                    }))
                }
                _ => {}
            }
        }
        (announcements, results)
    }

    /// With tool search off a tool a list change added is never offered or announced, and a
    /// call of it by a guessed name is refused as any unknown name is. With tool search on it is
    /// announced, and a call of it reaches the server.
    #[test]
    fn a_tool_a_list_change_added_is_callable_only_where_offered() {
        let unknown = |name: &str| {
            format!("<tool_use_error>Error: No such tool available: {name}</tool_use_error>")
        };
        let (announcements, results) = list_change_turn("m", "m", false);
        assert!(announcements.is_empty());
        assert_eq!(
            results,
            [
                "ok".into(),
                unknown("mcp__peer__late"),
                unknown("mcp__peer__nope")
            ]
        );

        let (announcements, results) = list_change_turn("m", "m", true);
        assert_eq!(
            announcements,
            [format!("{}mcp__peer__late", tool_search::NOW_AVAILABLE)]
        );
        assert_eq!(results[..2], ["ok", "ok"]);
        assert_eq!(results[2], unknown("mcp__peer__nope"));
    }

    /// Whether a list change is announced follows the Model of the running Turn, not the one the
    /// Session was launched with.
    #[test]
    fn a_list_change_is_announced_for_the_model_of_the_turn() {
        let without = "claude-3-5-sonnet-20241022";
        let (announcements, results) = list_change_turn("claude-opus-5-5", without, true);
        assert!(announcements.is_empty());
        assert!(results[1].contains("No such tool available: mcp__peer__late"));
        let (announcements, results) = list_change_turn(without, "claude-opus-5-5", true);
        assert_eq!(
            announcements,
            [format!("{}mcp__peer__late", tool_search::NOW_AVAILABLE)]
        );
        assert_eq!(results[1], "ok");
    }

    /// A tool a list change added in a Turn whose Model has no tool search is refused there; once
    /// the Session switches to a Model with tool search, the first reply's calls are followed by
    /// its announcement, once, and from then it is callable; a later Turn announces nothing.
    #[test]
    fn a_tool_added_without_tool_search_is_announced_after_a_switch() {
        let changing = Changing {
            server: mcp::Server {
                name: "peer".into(),
                source: "dynamic",
                display_name: Some("peer".into()),
                instructions: None,
                tools: vec![mcp::Tool {
                    title: None,
                    name: "echo".into(),
                    description: None,
                    input_schema: serde_json::json!({"type":"object"}),
                }],
            },
            added: Vec::new(),
        };
        let mut memory = Memory::default();
        let mut policy = Policy::default();
        for rule in ["mcp__peer__echo", "mcp__peer__late"] {
            policy.allow(Rule::parse(rule).unwrap(), Source::CliArg);
        }
        let (without, with) = ("claude-3-5-sonnet-20241022", "claude-opus-5-5");
        let mut actions = Actions::new(policy, places(), &mut memory).with_mcp(changing);
        actions.set_task_tools(Some(without), |_| None);
        let mut turn = |model: &str, calls: &[&[&str]]| {
            let mut replies = calls
                .iter()
                .map(|names| {
                    let uses = names
                        .iter()
                        .map(|name| {
                            Content::ToolUse(call(name, &format!("mcp__peer__{name}"), "{}"))
                        })
                        .collect();
                    reply_for(model, uses, "tool_use")
                })
                .chain([reply_for(
                    model,
                    vec![Content::Text("Done.".into())],
                    "end_turn",
                )]);
            let turn = run_turn(
                &mut actions,
                &[Message::User("go".into())],
                &mut |_| Ok(replies.next().unwrap()),
                &mut |_, _| panic!("unexpected permission question"),
                &mut |_| {},
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            turn.messages
                .iter()
                .flat_map(|message| match message {
                    Message::System(text) => vec![format!("system: {text}")],
                    Message::UserBlocks(blocks) => blocks
                        .iter()
                        .filter_map(|block| match block {
                            Content::ToolResult(result) => Some(result.content.clone()),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                })
                .collect::<Vec<_>>()
        };
        let unknown =
            "<tool_use_error>Error: No such tool available: mcp__peer__late</tool_use_error>";
        let announcement = format!("system: {}mcp__peer__late", tool_search::NOW_AVAILABLE);
        assert_eq!(turn(without, &[&["echo"], &["late"]]), ["ok", unknown]);
        assert_eq!(
            turn(with, &[&["late"], &["late"]]),
            [unknown, announcement.as_str(), "ok"]
        );
        assert_eq!(turn(with, &[&["late"]]), ["ok"]);
    }

    fn search_call(query: &str) -> ToolUse {
        call(
            "s",
            "ToolSearch",
            &serde_json::json!({"query":query}).to_string(),
        )
    }

    #[test]
    fn task_offers_in_the_shell() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/selection/task-tools-offer-by-model.json"
        ))
        .unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            if !case["name"].as_str().unwrap().starts_with("tty-") {
                continue;
            }
            // Deliberate difference (ADR 0059): another vendor's Model gets the four by default,
            // where the recording gives it none.
            if !case["mockTargetModel"].as_str().unwrap().contains("claude") {
                continue;
            }
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
            let model = case["mockTargetModel"].as_str().unwrap();
            actions.set_task_tools(Some(model), |_| None);
            let requests = &case["observed"]["launches"][0]["requests"];
            let initial = requests[0]["tools"].as_array().unwrap();
            let recorded = requests[0]["newMessages"].to_string();
            let names = |tools: &[Value]| {
                tools
                    .iter()
                    .map(|entry| entry.as_str().unwrap().trim_end_matches(" (defer_loading)"))
                    .filter(|name| tasks::is_task(name))
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            };
            let offered = |actions: &Actions<_>| {
                actions
                    .judged()
                    .offered_for(true, model)
                    .iter()
                    .filter(|t| tasks::is_task(t.name))
                    .map(|t| t.name.to_owned())
                    .collect::<Vec<_>>()
            };
            assert_eq!(offered(&actions), names(initial));
            let announcement = actions.judged().announcement_for(model).unwrap();
            for tool in [tasks::CREATE, tasks::GET, tasks::LIST, tasks::UPDATE] {
                assert_eq!(
                    announcement.lines().any(|n| n == tool.name),
                    recorded.contains(&format!("\\n{}\\n", tool.name)),
                    "{model}"
                );
            }
            let query = case["scriptedReplies"][0]["toolUse"]["input"]["query"]
                .as_str()
                .unwrap();
            search_turn_for(
                &mut actions,
                query,
                Answer::Unanswerable,
                &Cancel::default(),
                model,
                &mut |_| Ok(()),
            )
            .unwrap();
            let loaded = requests[1]["tools"].as_array().unwrap_or(initial);
            assert_eq!(offered(&actions), names(loaded), "{model}");
        }
    }

    /// The eight print cases: the four in the first request's tool list at once, only among the
    /// deferred tools, or absent from both.
    #[test]
    fn task_offers_by_model_in_print() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/selection/task-tools-offer-by-model-print.json"
        ))
        .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 8);
        for case in cases {
            let request = &case["expected"]["requests"][0];
            let model = request["model"].as_str().unwrap();
            let mut memory = Memory::default();
            let actions = Actions::new(Policy::default(), places(), &mut memory);
            actions.set_task_tools(Some(model), |_| None);
            let tools = actions
                .judged()
                .offered_for(true, model)
                .iter()
                .map(|t| t.name.to_owned())
                .collect::<Vec<_>>();
            let announcement = actions.judged().announcement_for(model).unwrap_or_default();
            for tool in [tasks::CREATE, tasks::GET, tasks::LIST, tasks::UPDATE] {
                assert_eq!(
                    tools.iter().any(|name| name == tool.name),
                    request["fiveInTools"][tool.name].as_bool().unwrap(),
                    "{model} {} in tools",
                    tool.name
                );
                assert_eq!(
                    announcement.lines().any(|line| line == tool.name),
                    request["fiveDeferred"][tool.name].as_bool().unwrap(),
                    "{model} {} deferred",
                    tool.name
                );
            }
            assert!(!tools.iter().any(|name| name == "TodoWrite"), "{model}");
        }
    }

    #[test]
    fn task_reads_use_the_session_list() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        actions.set_task_tools(Some("claude-sonnet-4-6"), |_| None);
        let mut replies = [
            reply_for(
                "claude-sonnet-4-6",
                vec![Content::ToolUse(search_call(
                    "select:TaskCreate,TaskGet,TaskList,TaskUpdate",
                ))],
                "tool_use",
            ),
            reply_for(
                "claude-sonnet-4-6",
                vec![
                    Content::ToolUse(call(
                        "c",
                        "TaskCreate",
                        r#"{"subject":"one","description":"first","activeForm":"Doing one"}"#,
                    )),
                    Content::ToolUse(call(
                        "u",
                        "TaskUpdate",
                        r#"{"taskId":"1","status":"in_progress"}"#,
                    )),
                    Content::ToolUse(call("g", "TaskGet", r#"{"taskId":"1"}"#)),
                    Content::ToolUse(call("l", "TaskList", "{}")),
                ],
                "tool_use",
            ),
            reply_for(
                "claude-sonnet-4-6",
                vec![Content::Text("Done.".into())],
                "end_turn",
            ),
        ]
        .into_iter();
        let mut reads = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Tasks".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!("unexpected permission question"),
            &mut |step| {
                if let Step::Answered(call, result, _) = step {
                    if matches!(call.name.as_str(), "TaskGet" | "TaskList") {
                        reads.push(serde_json::from_str::<Value>(&result.content).unwrap());
                    }
                }
            },
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let list = serde_json::json!(actions.judged().tasks());
        assert_eq!(list[0]["status"], "in_progress");
        assert_eq!(list[0]["activeForm"], "Doing one");
        assert_eq!(reads, [list[0].clone(), list]);
        actions.clear_session();
        assert!(actions.judged().tasks().is_empty());
    }

    #[test]
    fn task_offers_follow_the_request_model_and_keep_the_list() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_task_tools(Some("claude-opus-5-5"), |_| None);
        let offered = |actions: &Actions<_>, model: &str| {
            actions
                .judged()
                .offered_for(true, model)
                .iter()
                .filter(|t| tasks::is_task(t.name))
                .map(|t| t.name.to_owned())
                .collect::<Vec<_>>()
        };
        assert!(offered(&actions, "claude-opus-5-5").is_empty());
        assert!(actions
            .judged()
            .announcement_for("claude-opus-5-5")
            .unwrap()
            .lines()
            .all(|line| !tasks::is_task(line)));

        let search = search_call("select:TaskCreate,TaskGet,TaskList,TaskUpdate");
        let found = actions
            .judged()
            .search(&search, true, "claude-sonnet-4-6")
            .unwrap();
        actions.judged().discovery.loaded.extend(found.names);
        assert_eq!(
            offered(&actions, "claude-sonnet-4-6"),
            ["TaskCreate", "TaskGet", "TaskList", "TaskUpdate"]
        );
        let mut replies = [
            reply_for(
                "claude-sonnet-4-6",
                vec![Content::ToolUse(call(
                    "c",
                    "TaskCreate",
                    r#"{"subject":"one","description":"first"}"#,
                ))],
                "tool_use",
            ),
            reply_for(
                "claude-sonnet-4-6",
                vec![Content::Text("Done.".into())],
                "end_turn",
            ),
        ]
        .into_iter();
        run_turn(
            &mut actions,
            &[Message::User("Tasks".into())],
            &mut |_| Ok(replies.next().unwrap()),
            &mut |_, _| panic!("unexpected permission question"),
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let list = actions.judged().tasks().to_vec();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "1");

        assert!(offered(&actions, "claude-opus-5-5").is_empty());
        let refused = actions.check_for(&call("l", "TaskList", "{}"), "claude-opus-5-5");
        assert!(
            matches!(&refused, Check::Refuse(result, Report::Refused)
                if result.content.contains("No such tool available: TaskList")),
            "{refused:?}"
        );
        assert_eq!(actions.judged().tasks(), list.as_slice());
    }

    #[test]
    fn tool_search_inputs_print() {
        use serde_json::{json, Value};
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/context/tool-search-inputs-print.json"
        ))
        .unwrap();
        let cases = fixture["cases"].as_array().unwrap();
        assert_eq!(cases.len(), 44);
        let mut failures = Vec::new();
        for (index, case) in cases.iter().enumerate() {
            let input = case["input"].as_str().unwrap();
            let search = call("s", "ToolSearch", input);
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let mut replies = [
                reply(vec![Content::ToolUse(search)], "tool_use"),
                reply(vec![Content::Text("Done.".into())], "end_turn"),
            ]
            .into_iter();
            let turn = run_turn(
                &mut actions,
                &[Message::User("Search the tools.".into())],
                &mut |_| Ok(replies.next().unwrap()),
                &mut |_, _| panic!("unexpected question for {input}"),
                &mut |_| {},
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            let Message::UserBlocks(blocks) = &turn.messages[1] else {
                panic!("{input}")
            };
            let [Content::ToolResult(result)] = blocks.as_slice() else {
                panic!("{input}")
            };
            let tools = case["tools"].as_array().unwrap();
            let expected: Vec<_> = tools
                .iter()
                .map(|name| name.as_str().unwrap())
                .filter(|name| TOOLS.iter().any(|t| *name == t.name))
                .collect();
            if !tools.is_empty() && expected.is_empty() {
                continue;
            }
            let error = match result.outcome {
                Outcome::Ran(flag) => flag,
                Outcome::NotRun => Some(true),
                Outcome::Unknown => panic!("{input}"),
            };
            let names: Vec<_> = result
                .content
                .lines()
                .filter_map(|line| line.strip_prefix("<function>"))
                .map(|line| {
                    let tool: Value =
                        serde_json::from_str(line.strip_suffix("</function>").unwrap()).unwrap();
                    tool["name"].as_str().unwrap().to_owned()
                })
                .collect();
            let loaded = expected
                .iter()
                .copied()
                .filter(|name| deferred(name))
                .collect();
            if error != case.get("is_error").map(|v| v.as_bool().unwrap())
                || names != expected
                || actions.judged().discovery.loaded != loaded
                || (!case["text"].as_array().unwrap().is_empty()
                    && case["text"] != json!([result.content]))
            {
                failures.push(index + 1);
                eprintln!(
                    "row {} {input}: {error:?} {names:?} {}",
                    index + 1,
                    result.content
                );
            }
        }
        assert!(failures.is_empty(), "failed rows {failures:?}");
    }

    fn search_turn(
        actions: &mut Actions<&mut Memory>,
        query: &str,
        answer: Answer,
        cancel: &Cancel,
        record: &mut dyn FnMut(&Message) -> Result<(), String>,
    ) -> Result<Turn, TurnError> {
        search_turn_for(actions, query, answer, cancel, "m", record)
    }

    fn search_turn_for(
        actions: &mut Actions<&mut Memory>,
        query: &str,
        answer: Answer,
        cancel: &Cancel,
        model: &str,
        record: &mut dyn FnMut(&Message) -> Result<(), String>,
    ) -> Result<Turn, TurnError> {
        let mut replies = vec![
            reply_for(model, vec![Content::Text("Done.".into())], "end_turn"),
            reply_for(
                model,
                vec![Content::ToolUse(search_call(query))],
                "tool_use",
            ),
        ];
        run_turn(
            actions,
            &[Message::User("Find tools.".into())],
            &mut |_| Ok(replies.pop().unwrap()),
            &mut |_, question| {
                assert_eq!(
                    question.offer,
                    Offer::Rule(Rule::parse("ToolSearch").unwrap())
                );
                answer.clone()
            },
            &mut |_| {},
            cancel,
            record,
        )
    }

    #[test]
    fn tool_search_cancelled_turn_records_no_hit() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let cancel = Cancel::default();
        cancel.cancel();
        let mut records = Vec::new();
        let turn = search_turn(
            &mut actions,
            "select:NotebookEdit",
            Answer::Yes,
            &cancel,
            &mut |m| {
                records.push(m.clone());
                Ok(())
            },
        )
        .unwrap();
        assert!(turn.stopped);
        assert_eq!(
            records[1],
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::not_run(
                "s", REJECTED
            ))])
        );
        assert!(actions.judged().discovery.loaded.is_empty());
    }

    #[test]
    fn tool_search_cancelled_before_append_rejects_computed_hit() {
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let cancel = Cancel::default();
        let search = actions
            .judged()
            .search(&search_call("select:NotebookEdit"), true, "")
            .unwrap();
        assert!(search.text.contains("NotebookEdit"));
        let answer = (
            ToolResult::ran("s", search.text, None),
            Report::Ran {
                grant: Grant::Mode,
                shell: None,
                change: None,
            },
        );
        cancel.cancel();
        let mut records = Vec::new();
        let (_, report) = actions
            .record_search(answer, search.names, &cancel, |message, _| {
                records.push(message.clone());
                Ok(())
            })
            .unwrap();
        assert_eq!(report, Report::Rejected);
        assert_eq!(
            records,
            [Message::UserBlocks(vec![Content::ToolResult(
                ToolResult::not_run("s", REJECTED)
            )])]
        );
        assert!(actions.judged().discovery.loaded.is_empty());
    }

    #[test]
    fn tool_search_deny_during_append_only_hides_the_hit() {
        use crate::domain::permission::Kind;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let shared = actions.judgement();
        let deny = Rule::parse("WebFetch").unwrap();
        search_turn(
            &mut actions,
            "select:WebFetch",
            Answer::Yes,
            &Cancel::default(),
            &mut |message| {
                if let Message::UserBlocks(_) = message {
                    judged(&shared)
                        .policy
                        .add(Kind::Deny, deny.clone(), Source::Local);
                }
                Ok(())
            },
        )
        .unwrap();
        assert!(!actions.offered().iter().any(|t| t.name == "WebFetch"));
        assert!(actions
            .judged()
            .policy
            .remove(Kind::Deny, &deny, Source::Local));
        assert!(actions.offered().iter().any(|t| t.name == "WebFetch"));
    }

    #[test]
    fn tool_search_failed_record_does_not_load() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let result = search_turn(
            &mut actions,
            "NotebookEdit",
            Answer::Yes,
            &Cancel::default(),
            &mut |m| {
                if matches!(m, Message::UserBlocks(_)) {
                    return Err("disk full".into());
                }
                Ok(())
            },
        );
        assert!(matches!(result, Err(TurnError::Failed(why)) if why.contains("disk full")));
        assert!(actions.judged().discovery.loaded.is_empty());
    }

    /// fixtures/context/tool-search-select-print.json, eagerName.
    #[test]
    fn tool_search_exact_offered_names_only_return_definitions() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let before = actions.offered();
        for query in ["select:Read", "read"] {
            let turn = search_turn(
                &mut actions,
                query,
                Answer::Yes,
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            let Message::UserBlocks(blocks) = &turn.messages[1] else {
                panic!()
            };
            let Content::ToolResult(result) = &blocks[0] else {
                panic!()
            };
            let definition = result
                .content
                .strip_prefix("<functions>\n<function>")
                .unwrap()
                .strip_suffix("</function>\n</functions>")
                .unwrap();
            let value: serde_json::Value = serde_json::from_str(definition).unwrap();
            assert_eq!(value["name"], "Read");
            // fixtures/context/read-tool-results-more-print.json, retry of big.txt.
            let schema = &value["parameters"];
            let flag = &schema["properties"]["allow_large"];
            assert_eq!(flag["type"], "boolean");
            assert!(!flag["description"].as_str().unwrap().is_empty());
            assert_eq!(schema["required"], serde_json::json!(["file_path"]));
            assert_eq!(schema["additionalProperties"], false);
            assert_eq!(actions.offered(), before);
            assert!(actions.judged().discovery.loaded.is_empty());
        }
    }

    #[test]
    fn tool_search_switch_and_deny() {
        use crate::domain::permission::Kind;
        for switch in [true, false] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory)
                .with_tool_search(|_| switch.then(|| "false".into()));
            let suffix = if switch {
                ""
            } else {
                actions.judged().policy.add(
                    Kind::Deny,
                    Rule::parse("ToolSearch").unwrap(),
                    Source::Local,
                );
                ". ToolSearch is disabled for this session, in subagents as well as here."
            };
            let Check::Refuse(result, _) = actions.check(&search_call("Read")) else {
                panic!()
            };
            assert_eq!(result.content, format!("<tool_use_error>Error: No such tool available: ToolSearch{suffix}</tool_use_error>"));
            assert_eq!(
                actions.offered().iter().map(|t| t.name).collect::<Vec<_>>(),
                [
                    "Bash",
                    "Edit",
                    "Glob",
                    "Grep",
                    "Monitor",
                    "NotebookEdit",
                    "Read",
                    "TaskStop",
                    "WebFetch",
                    "WebSearch",
                    "Write"
                ]
            );
        }
    }

    #[test]
    fn question_unsupported() {
        use serde_json::json;
        let item = json!({"question":"Which?", "header":"Color", "multiSelect":false,
            "options":[{"label":"Red","description":"R"},{"label":"Blue","description":"B"}]});
        let mut many = item.clone();
        many["multiSelect"] = json!(true);
        let mut preview = item.clone();
        preview["options"][1]["preview"] = json!("");
        let mut second = item.clone();
        second["question"] = json!("Which next?");
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        let single = call(
            "q",
            "AskUserQuestion",
            &json!({"questions":[item]}).to_string(),
        );
        let Check::Collect(collected) = actions.check(&single) else {
            panic!("expected dialog for valid single-choice question");
        };
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0].question, "Which?");
        assert_eq!(
            collected[0].options,
            vec![("Red".into(), "R".into()), ("Blue".into(), "B".into()),]
        );
        for questions in [json!([item, second]), json!([many])] {
            let q = call(
                "q",
                "AskUserQuestion",
                &json!({"questions":questions}).to_string(),
            );
            assert!(
                matches!(actions.check(&q), Check::Collect(_)),
                "expected dialog: {questions}"
            );
        }
        let q = call(
            "q",
            "AskUserQuestion",
            &json!({"questions":[preview]}).to_string(),
        );
        let Check::Refuse(result, Report::Refused) = actions.check(&q) else {
            panic!("unexpected dialog for preview")
        };
        assert_eq!(
            result,
            ToolResult::not_run(
                "q",
                "<tool_use_error>AskUserQuestion in this build takes options with no preview. Ask again in that form.</tool_use_error>"
            )
        );
    }

    #[test]
    fn question_reserved_label() {
        use serde_json::json;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        for label in [
            "[No preference]",
            "\u{feff} [No\t \u{a0}preference]\n",
            "[no preference]",
            "[No\u{85}preference]",
        ] {
            let input = json!({"questions":[{"question":"Which?", "header":"Color", "multiSelect":false,
                "options":[{"label":"Red","description":"R"},{"label":label,"description":"B"}]}]});
            let q = call("q", "AskUserQuestion", &input.to_string());
            if label.starts_with("[no") || label.contains('\u{85}') {
                let Check::Collect(collected) = actions.check(&q) else {
                    panic!("allowed label refused: {label:?}");
                };
                let labels: Vec<&str> = collected[0]
                    .options
                    .iter()
                    .map(|(text, _)| text.as_str())
                    .collect();
                assert_eq!(labels, vec!["Red", label]);
            } else {
                let Check::Refuse(result, Report::Refused) = actions.check(&q) else {
                    panic!("reserved label offered")
                };
                assert_eq!(
                    result,
                    ToolResult::not_run(
                        "q",
                        r#"<tool_use_error>InputValidationError: The label "[No preference]" is reserved for a skipped question. Reword that option and ask again.</tool_use_error>"#
                    )
                );
            }
        }
    }

    #[test]
    fn ask_user_question_still_needs_an_answer_in_bypass_and_plan() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../tests/fixtures/authorization/ask-user-question-invalid-and-modes-120x40.json"
        ))
        .unwrap();
        let input = &fixture["cases"][3]["scriptedReplies"][0]["toolUse"]["input"];
        let question = call("id", "AskUserQuestion", &input.to_string());
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        for mode in [Mode::BypassPermissions, Mode::Plan] {
            actions.set_mode(mode);
            assert!(matches!(actions.check(&question), Check::Collect(_)));
        }
    }

    #[test]
    fn tool_search_ask_modes_and_print() {
        use crate::domain::permission::Kind;
        for mode in [
            Mode::Default,
            Mode::AcceptEdits,
            Mode::Plan,
            Mode::BypassPermissions,
            Mode::DontAsk,
        ] {
            for answer in [Answer::Yes, Answer::No, Answer::Unanswerable] {
                let mut memory = Memory::default();
                let mut actions = Actions::new(Policy::default(), places(), &mut memory);
                actions.set_mode(mode);
                actions.judged().policy.add(
                    Kind::Ask,
                    Rule::parse("ToolSearch").unwrap(),
                    Source::Local,
                );
                let turn = search_turn(
                    &mut actions,
                    "WebFetch",
                    answer.clone(),
                    &Cancel::default(),
                    &mut |_| Ok(()),
                )
                .unwrap();
                let denied = mode == Mode::DontAsk || answer == Answer::Unanswerable;
                assert_eq!(turn.denials.len(), usize::from(denied));
                assert_eq!(turn.stopped, !denied && answer == Answer::No);
                assert_eq!(
                    actions.judged().discovery.loaded.contains("WebFetch"),
                    !denied && answer == Answer::Yes
                );
            }
        }
    }

    #[test]
    fn tool_search_restore_requires_a_complete_correlated_success() {
        use crate::domain::journal::Record;
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let search = Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(
            search_call("WebFetch"),
        )]));
        let hit = actions
            .judged()
            .search(&search_call("WebFetch"), true, "")
            .unwrap()
            .text;
        let result = |text: &str, outcome| {
            let mut result = ToolResult::ran("s", text, None);
            result.outcome = outcome;
            Record::Message(Message::UserBlocks(vec![Content::ToolResult(result)]))
        };
        let ok = result(&hit, Outcome::Ran(None));
        actions.restore_tools(&[search.clone(), ok.clone()]);
        assert!(actions.judged().discovery.loaded.contains("WebFetch"));
        for outcome in [Outcome::Ran(Some(true)), Outcome::NotRun, Outcome::Unknown] {
            actions.restore_tools(&[search.clone(), result(&hit, outcome)]);
            assert!(actions.judged().discovery.loaded.is_empty());
        }
        actions.restore_tools(std::slice::from_ref(&ok));
        assert!(actions.judged().discovery.loaded.is_empty());
        for broken in [
            hit.lines().nth(1).unwrap(),
            hit.trim_end_matches("</functions>"),
            &hit.replace("</functions>", "<function>broken</function>\n</functions>"),
        ] {
            actions.restore_tools(&[search.clone(), result(broken, Outcome::Ran(None))]);
            assert!(actions.judged().discovery.loaded.is_empty(), "{broken}");
        }
    }

    #[test]
    fn tool_search_restore_accepts_explicit_false() {
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let call = search_call("WebFetch");
        let hit = actions.judged().search(&call, true, "").unwrap().text;
        let messages = [
            Message::AssistantBlocks(vec![Content::ToolUse(call)]),
            Message::UserBlocks(vec![Content::ToolResult(ToolResult::ran(
                "s",
                hit,
                Some(false),
            ))]),
        ];
        actions.restore_messages(messages.iter());
        assert!(actions.judged().discovery.loaded.contains("WebFetch"));
    }

    #[test]
    fn tool_search_restore_stops_at_boundaries_and_excludes_disabled_tools() {
        use crate::domain::journal::Record;
        let mut memory = Memory::default();
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        let call = search_call("WebSearch");
        let hit = actions.judged().search(&call, true, "").unwrap().text;
        let search = Record::Message(Message::AssistantBlocks(vec![Content::ToolUse(call)]));
        let ok = Record::Message(Message::UserBlocks(vec![Content::ToolResult(
            ToolResult::ran("s", hit, None),
        )]));
        for boundary in [
            Record::NoResponse,
            Record::Message(Message::User("next".into())),
            Record::Prompt {
                message: Message::User("next".into()),
                model: "m".into(),
            },
            Record::Message(Message::Summary("summary".into())),
        ] {
            actions.restore_tools(&[search.clone(), boundary, ok.clone()]);
            assert!(actions.judged().discovery.loaded.is_empty());
        }
        let actions = actions.with_web_search(web_search::Service::Off);
        actions.restore_tools(&[search, ok]);
        assert!(actions.judged().discovery.loaded.is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn tool_search_discovery_preserves_target_permissions() {
        use crate::domain::journal::Record;
        use crate::domain::permission::Kind;
        let read = call("r", "Read", r#"{"file_path":"nb.ipynb"}"#);
        for (target, rule) in [
            (
                call(
                    "e",
                    "NotebookEdit",
                    r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x"}"#,
                ),
                "Edit(nb.ipynb)",
            ),
            (
                call(
                    "f",
                    "WebFetch",
                    r#"{"url":"https://example.org","prompt":"page"}"#,
                ),
                "WebFetch(domain:example.org)",
            ),
            (
                call("w", "WebSearch", r#"{"query":"garden birds"}"#),
                "WebSearch",
            ),
        ] {
            for kind in [Kind::Allow, Kind::Ask, Kind::Deny] {
                let mut policy = Policy::default();
                if target.name == "WebSearch" && kind == Kind::Deny {
                    // A bare deny removes WebSearch from the pool. DontAsk denies an offered call.
                    policy.mode = Mode::DontAsk;
                } else {
                    policy.add(kind, Rule::parse(rule).unwrap(), Source::Local);
                }
                let mut memory = Memory::default();
                memory.files.insert(
                    PathBuf::from(r"D:\p\ws\nb.ipynb"),
                    br#"{"cells":[{"cell_type":"markdown","id":"c1","source":"one"}]}"#.to_vec(),
                );
                let mut actions = Actions::new(policy.clone(), places(), &mut memory);
                actions.run(&read, Grant::Workspace, &Cancel::default());
                let before = actions.check(&target);
                assert!(
                    matches!(
                        (&before, kind),
                        (Check::Run(_), Kind::Allow)
                            | (Check::Ask(_), Kind::Ask)
                            | (Check::Refuse(_, Report::Denied), Kind::Deny)
                    ) || matches!(
                        (&before, kind),
                        (Check::ModeDenied(_), Kind::Deny) if target.name == "WebSearch"
                    ),
                    "{target:?} {kind:?}: {before:?}"
                );
                let mut records = Vec::new();
                search_turn(
                    &mut actions,
                    &target.name,
                    Answer::Yes,
                    &Cancel::default(),
                    &mut |m| {
                        records.push(Record::Message(m.clone()));
                        Ok(())
                    },
                )
                .unwrap();
                assert!(actions.offered().iter().any(|t| t.name == target.name));
                assert_eq!(actions.check(&target), before);
                let mut reopened = Actions::new(policy, places(), &mut memory);
                reopened.restore_tools(&records);
                reopened.run(&read, Grant::Workspace, &Cancel::default());
                assert!(reopened.offered().iter().any(|t| t.name == target.name));
                assert_eq!(reopened.check(&target), before);
            }
        }
    }

    /// fixtures/context/tool-search-120x40.json and tool-search-select-print.json.
    /// A match supplies text and an ordinary definition, never permission.
    #[test]
    fn tool_search_rules_and_availability() {
        use crate::domain::permission::Kind;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory)
            .with_web_search(web_search::Service::Off);
        let search = call(
            "s",
            "ToolSearch",
            r#"{"query":"select:WebFetch,WebSearch,NotebookEdit"}"#,
        );
        let add = |a: &Actions<_>, kind, name: &str| {
            a.judged()
                .policy
                .add(kind, Rule::parse(name).unwrap(), Source::Local)
        };
        add(&actions, Kind::Deny, "NotebookEdit");
        let announced = actions.judged().announcement().unwrap();
        assert_eq!(
            announced.lines().skip(1).collect::<Vec<_>>(),
            ["Monitor", "TaskStop", "WebFetch"]
        );
        assert!(actions
            .offered()
            .iter()
            .all(|t| !t.description.contains("WebSearch")));
        assert!(matches!(actions.check(&search), Check::Run(_)));
        let turn = search_turn(
            &mut actions,
            search.text("query").unwrap(),
            Answer::Yes,
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        let Message::UserBlocks(blocks) = &turn.messages[1] else {
            panic!()
        };
        let Content::ToolResult(result) = &blocks[0] else {
            panic!()
        };
        assert!(result.content.contains("WebFetch"));
        assert!(!result.content.contains("WebSearch") && !result.content.contains("NotebookEdit"));
        assert!(actions.offered().iter().any(|t| t.name == "WebFetch"));
        actions.clear_session();
        assert!(!actions.offered().iter().any(|t| t.name == "WebFetch"));
        add(&actions, Kind::Ask, "ToolSearch");
        assert!(matches!(
            actions.check(&search),
            Check::Ask(Question {
                ask: Ask::ToolSearch {
                    source: Source::Local,
                    ..
                },
                ..
            })
        ));
        add(&actions, Kind::Deny, "WebFetch");
        add(&actions, Kind::Deny, "TaskStop");
        add(&actions, Kind::Deny, "Monitor");
        assert!(!actions.offered().iter().any(|t| t.name == "ToolSearch"));
        assert_eq!(actions.judged().announcement(), None);
        assert!(
            matches!(actions.check(&search),Check::Refuse(result,_) if result.content.contains("ToolSearch is disabled"))
        );
    }

    /// fixtures/authorization/notebook-edit-print.json, expected.rule and invalidNotebook.
    #[test]
    #[cfg(windows)]
    fn notebook_edit_checks_read_then_change_then_cell_before_asking() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        let read = call("r", "Read", r#"{"file_path":"nb.ipynb"}"#);
        let edit = call(
            "e",
            "NotebookEdit",
            r#"{"notebook_path":"nb.ipynb","cell_id":"nope","new_source":"x"}"#,
        );
        let refused = |text: &str| {
            Check::Refuse(
                ToolResult::not_run("e", format!("<tool_use_error>{text}</tool_use_error>")),
                Report::Refused,
            )
        };
        assert_eq!(actions.check(&edit), refused(NOT_READ));
        let invalid = b"{ not json";
        actions.effects.write(&path, invalid).unwrap();
        let cancel = Cancel::default();
        let invalid_read = |actions: &mut Actions<&mut Memory>| {
            let (result, report) = actions.run(&read, Grant::Workspace, &cancel);
            assert_eq!(report, Report::Refused);
            assert!(result
                .content
                .starts_with("Notebook file is not valid JSON"));
        };
        invalid_read(&mut actions);
        assert_eq!(actions.check(&edit), refused(NOT_READ));
        let valid = br#"{"cells":[{"id":"c1","cell_type":"code","source":["one"]}]}"#;
        actions.effects.write(&path, valid).unwrap();
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(result.content, r#"<cell id="c1">one</cell id="c1">"#);
        assert_eq!(
            actions.check(&edit),
            refused("Cell with ID \"nope\" not found in notebook.")
        );
        assert_eq!(actions.effects.read(&path).unwrap(), valid);
        actions.effects.write(&path, invalid).unwrap();
        assert_eq!(actions.check(&edit), refused(CHANGED_SINCE_READ));
        invalid_read(&mut actions);
        assert_eq!(actions.check(&edit), refused(CHANGED_SINCE_READ));
        assert_eq!(actions.effects.read(&path).unwrap(), invalid);
    }

    /// fixtures/authorization/notebook-edit-more-print.json, expected.schema and inputChecks:
    /// what the schema refuses, then the checks in the comparator's order, each before the next.
    #[test]
    #[cfg(windows)]
    fn notebook_edit_checks_its_schema_then_path_cell_type_read_and_file() {
        let mut memory = Memory::default();
        memory.folders.push(PathBuf::from(r"D:\p\ws\dir.ipynb"));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let checked = |actions: &mut Actions<&mut Memory>, input: &str| match actions.check(&call(
            "e",
            "NotebookEdit",
            input,
        )) {
            Check::Refuse(result, Report::Refused) => result.content,
            other => panic!("{input}: {other:?}"),
        };
        for input in [
            r#"{"notebook_path":"nb.ipynb","cell_id":1,"new_source":"x"}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","cell_type":"raw"}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","extra":1}"#,
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","edit_mode":"delete"}"#,
        ] {
            assert_eq!(
                checked(&mut actions, input),
                "<tool_use_error>InputValidationError: NotebookEdit failed due to missing or \
                 invalid input</tool_use_error>"
            );
        }
        let wrapped = |text: &str| format!("<tool_use_error>{text}</tool_use_error>");
        // The extension comes first, whatever else is wrong, and its case counts.
        for path in ["notes.txt", "UPPER.IPYNB", "folder", ""] {
            let input =
                format!(r#"{{"notebook_path":"{path}","new_source":"x","edit_mode":"insert"}}"#);
            assert_eq!(
                checked(&mut actions, &input),
                wrapped(NOT_A_NOTEBOOK_PATH),
                "{path}"
            );
        }
        assert_eq!(
            checked(
                &mut actions,
                r#"{"notebook_path":"nb.ipynb","new_source":"x","edit_mode":"insert"}"#
            ),
            wrapped("Cell type is required when using edit_mode=insert.")
        );
        for path in ["nb.ipynb", "dir.ipynb"] {
            let input = format!(r#"{{"notebook_path":"{path}","new_source":"x"}}"#);
            assert_eq!(checked(&mut actions, &input), wrapped(NOT_READ), "{path}");
        }
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        let notebook =
            br#"{"cells":[{"cell_type":"code","source":["one"]}],"nbformat":4,"nbformat_minor":4}"#;
        actions.effects.write(&path, notebook).unwrap();
        let cancel = Cancel::default();
        let read = call(
            "r",
            "Read",
            r#"{"file_path":"nb.ipynb","offset":5,"limit":1}"#,
        );
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(
            result.content,
            r#"<cell id="cell-0">one</cell id="cell-0">"#
        );
        assert_eq!(
            checked(
                &mut actions,
                r#"{"notebook_path":"nb.ipynb","new_source":"x"}"#
            ),
            wrapped("Cell ID must be specified when not inserting a new cell.")
        );
        // An insert that names no cell is proposed, at the start and without an ID.
        let insert = call(
            "e",
            "NotebookEdit",
            r#"{"notebook_path":"nb.ipynb","new_source":"x","edit_mode":"insert","cell_type":"markdown"}"#,
        );
        let Check::Ask(question) = actions.check(&insert) else {
            panic!("an insert asks in the default mode")
        };
        let cell = question.change.unwrap().cell.unwrap();
        assert_eq!(cell.result(), "Inserted a new cell with x");
        actions.effects.files.clear();
        assert_eq!(
            checked(
                &mut actions,
                r#"{"notebook_path":"nb.ipynb","cell_id":"cell-0","new_source":"x"}"#
            ),
            wrapped(
                "Error calling tool (NotebookEdit): ENOENT: no such file or directory, stat \
                 'D:\\p\\ws\\nb.ipynb'"
            )
        );
    }

    /// An accepted edit is written, and the notebook read again shows the new cell among the
    /// others, whose outputs and metadata the file keeps
    /// (fixtures/authorization/notebook-edit-more-print.json, expected.replace and insert).
    #[test]
    #[cfg(windows)]
    fn notebook_edit_runs_and_the_notebook_reads_back_with_its_other_cells() {
        let notebook = serde_json::json!({
            "cells": [
                {"cell_type": "code", "execution_count": 2, "id": "c1", "metadata": {"tags": ["keep"]},
                 "outputs": [{"name": "stdout", "output_type": "stream", "text": ["out\n"]}],
                 "source": ["one"]},
                {"cell_type": "markdown", "id": "c2", "metadata": {}, "source": ["# Two"]},
            ],
            "metadata": {"language_info": {"name": "python"}}, "nbformat": 4, "nbformat_minor": 5
        });
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        let mut memory = Memory::default();
        memory
            .files
            .insert(path.clone(), notebook.to_string().into_bytes());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let cancel = Cancel::default();
        let read = call("r", "Read", r#"{"file_path":"nb.ipynb"}"#);
        let first = "<cell id=\"c1\">one</cell id=\"c1\">\n\nout\n";
        let second = "<cell id=\"c2\"><cell_type>markdown</cell_type># Two</cell id=\"c2\">";
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(result.content, format!("{first}\n{second}"));
        let edit = call(
            "e",
            "NotebookEdit",
            r##"{"notebook_path":"nb.ipynb","cell_id":"c2","new_source":"# New"}"##,
        );
        assert_eq!(actions.check(&edit), Check::Run(Grant::Mode));
        let (result, report) = actions.run(&edit, Grant::Mode, &cancel);
        assert_eq!(result.content, "Updated cell c2 with # New");
        assert!(matches!(report, Report::Ran { .. }));
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(
            result.content,
            format!("{first}\n{}", second.replace("# Two", "# New"))
        );
        let written: Value = serde_json::from_slice(&actions.effects.read(&path).unwrap()).unwrap();
        let mut expected = notebook;
        expected["cells"][1]["source"] = Value::from("# New");
        assert_eq!(written, expected);
        // The next edit needs no Read between: the Session knows what it wrote.
        let insert = call(
            "e2",
            "NotebookEdit",
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","edit_mode":"insert","cell_type":"code"}"#,
        );
        assert_eq!(actions.check(&insert), Check::Run(Grant::Mode));
        let (result, _) = actions.run(&insert, Grant::Mode, &cancel);
        assert!(
            result.content.starts_with("Inserted cell "),
            "{}",
            result.content
        );
        let (result, _) = actions.run(&read, Grant::Workspace, &cancel);
        let cells: Vec<&str> = result.content.split("\n<cell id=").collect();
        assert_eq!(cells.len(), 3, "{}", result.content);
        assert!(cells[1].contains("\">x</cell id=\""), "{}", cells[1]);
    }

    /// fixtures/authorization/notebook-edit-more-print.json, deny-edit-rule,
    /// deny-edit-rule-after-input-checks, deny-tool-rule-with-path, ask-edit-rule, ask-tool-rule
    /// and attachments-and-removed-file: the rules come after the input checks, and the
    /// attachments check after the rules.
    #[test]
    #[cfg(windows)]
    fn notebook_edit_meets_its_rules_after_its_input_checks() {
        let notebook = br#"{"cells":[{"attachments":{"a.png":{}},"cell_type":"markdown","id":"c1","source":"one"}]}"#;
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        let edit = |input: &str| call("e", "NotebookEdit", input);
        let replace = edit(r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x"}"#);
        let checked = |rules: SourceSettings, read: bool, call: &ToolUse| {
            let mut memory = Memory::default();
            memory.files.insert(path.clone(), notebook.to_vec());
            let launch = Launch {
                mode: Some(Mode::AcceptEdits),
                ..Launch::default()
            };
            let policy = Policy::new(&launch, &[(Source::User, &rules)], true);
            let mut actions = Actions::new(policy, places(), &mut memory);
            if read {
                let read = call_read();
                actions.run(&read, Grant::Workspace, &Cancel::default());
            }
            let check = actions.check(call);
            let ran = matches!(check, Check::Run(_))
                .then(|| actions.run(call, Grant::Mode, &Cancel::default()));
            (check, ran)
        };
        fn call_read() -> ToolUse {
            call("r", "Read", r#"{"file_path":"nb.ipynb"}"#)
        }
        let rules = |list: &str, rule: &str| {
            let rule = vec![Rule::parse(rule).unwrap()];
            match list {
                "deny" => SourceSettings {
                    deny: rule,
                    ..SourceSettings::default()
                },
                _ => SourceSettings {
                    ask: rule,
                    ..SourceSettings::default()
                },
            }
        };
        let denied = Check::Refuse(
            ToolResult::not_run("e", r"Permission to edit D:\p\ws\nb.ipynb has been denied."),
            Report::Denied,
        );
        assert_eq!(
            checked(rules("deny", "Edit(nb.ipynb)"), true, &replace).0,
            denied
        );
        let unread = Check::Refuse(
            ToolResult::not_run("e", format!("<tool_use_error>{NOT_READ}</tool_use_error>")),
            Report::Refused,
        );
        assert_eq!(
            checked(rules("deny", "Edit(nb.ipynb)"), false, &replace).0,
            unread
        );
        // A NotebookEdit rule that names a path matches nothing.
        let (check, _) = checked(rules("deny", "NotebookEdit(nb.ipynb)"), true, &replace);
        assert_eq!(check, Check::Run(Grant::Mode));
        let asked = |rule: &str| match checked(rules("ask", rule), true, &replace).0 {
            Check::Ask(question) => unanswered_text("NotebookEdit", &question.ask),
            other => panic!("{rule}: {other:?}"),
        };
        assert_eq!(
            asked("Edit(nb.ipynb)"),
            r"Ryuzi requested permissions to write to D:\p\ws\nb.ipynb, but you haven't granted it yet."
        );
        assert_eq!(
            asked("NotebookEdit"),
            "Ryuzi requested permissions to use NotebookEdit, but you haven't granted it yet."
        );
        // A code cell cannot hold attachments: the call passes the checks and fails when it
        // runs, its text as it is, and under a deny rule it is denied instead.
        let typed = edit(
            r#"{"notebook_path":"nb.ipynb","cell_id":"c1","new_source":"x","cell_type":"code"}"#,
        );
        assert_eq!(
            checked(rules("deny", "Edit(nb.ipynb)"), true, &typed).0,
            denied
        );
        let (check, ran) = checked(SourceSettings::default(), true, &typed);
        assert_eq!(check, Check::Run(Grant::Mode));
        let (result, report) = ran.unwrap();
        assert_eq!(report, Report::Refused);
        assert!(result
            .content
            .starts_with("The notebook was not changed: this cell has attachments"));
    }

    /// fixtures/authorization/notebook-edit-more-print.json, read-valid, read-broken and
    /// read-large: a notebook with no cells, a folder named as a notebook, cells over the limit.
    #[test]
    #[cfg(windows)]
    fn notebook_read_reports_no_cells_a_folder_and_cells_over_the_limit() {
        let mut memory = Memory::default();
        memory.folders.push(PathBuf::from(r"D:\p\ws\dir.ipynb"));
        memory.folders.push(PathBuf::from(r"D:\p\ws\dir"));
        let empty = PathBuf::from(r"D:\p\ws\empty.IPYNB");
        memory.files.insert(empty, br#"{"cells":[]}"#.to_vec());
        let large = serde_json::json!({"cells": [{"cell_type": "code", "id": "c", "source": "s".repeat(300_000)}]});
        let path = PathBuf::from(r"D:\p\ws\large.ipynb");
        memory.files.insert(path, large.to_string().into_bytes());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let mut read = |file: &str| {
            let read = call("r", "Read", &format!(r#"{{"file_path":"{file}"}}"#));
            let (result, report) = actions.run(&read, Grant::Workspace, &Cancel::default());
            (result.content, matches!(report, Report::Ran { .. }))
        };
        assert_eq!(read("empty.IPYNB"), (NO_CELLS.to_owned(), true));
        assert_eq!(
            read("dir.ipynb"),
            (
                "EISDIR: illegal operation on a directory, read".to_owned(),
                false
            )
        );
        assert_eq!(
            read("dir"),
            (
                r"EISDIR: illegal operation on a directory, read 'D:\p\ws\dir'".to_owned(),
                false
            )
        );
        let (text, ran) = read("large.ipynb");
        assert!(!ran);
        assert!(
            text.starts_with(
                "Notebook content (293KB) exceeds maximum allowed size (256KB). Use Bash with jq \
                 to read specific portions:\n  cat <notebook_path> | jq '.cells[:20]' # First 20 \
                 cells\n"
            ),
            "{text}"
        );
        assert!(text.ends_with("| .source' # All code sources"), "{text}");
    }

    /// Effects in memory: files, folders, links (a path and where it leads), paths missing
    /// behind a link, a shell whose
    /// commands print nothing, and background commands, each of which ends, with the exit code
    /// `code`, while the next command runs, or, once `release` is raised, by the next look for an
    /// end. A monitor is a background command that nobody keeps: its watch is told what it
    /// wrote by the test, and only the Actions' look stops it. With `no_shell` there is no shell.
    #[derive(Default)]
    struct Memory {
        no_shell: bool,
        no_output: bool,
        code: i32,
        release: Option<std::rc::Rc<std::cell::Cell<bool>>>,
        shell_home: Option<String>,
        shell_result: Option<ShellRun>,
        unreadable: Option<PathBuf>,
        during_bash: Option<Box<dyn FnOnce()>>,
        leave_on_probe: std::cell::Cell<Option<SharedJudgement>>,
        enter_on_plan_probe: std::cell::Cell<Option<SharedJudgement>>,
        files: HashMap<PathBuf, Vec<u8>>,
        folders: Vec<PathBuf>,
        commands: Vec<String>,
        links: Vec<(PathBuf, PathBuf)>,
        missing: Vec<PathBuf>,
        running: Vec<String>,
        ended: std::collections::VecDeque<String>,
        stops: Vec<String>,
        page: Option<web_fetch::Page>,
    }

    impl Effects for &mut Memory {
        fn has_shell(&self) -> bool {
            !self.no_shell
        }

        fn shell_home(&self) -> Option<&str> {
            self.shell_home.as_deref()
        }

        fn bash(
            &mut self,
            command: &ShellCommand<'_>,
            cancel: &Cancel,
        ) -> Result<ShellRun, String> {
            self.commands.push(command.command.to_owned());
            if let Some(change) = self.during_bash.take() {
                change();
            }
            self.ended.extend(self.running.drain(..));
            if let Some(result) = self.shell_result.take() {
                return Ok(result);
            }
            Ok(ShellRun {
                code: Some(0),
                interrupted: cancel.is_cancelled(),
                ..ShellRun::default()
            })
        }

        /// A task `b{n}`, the `n`th started when none was stopped, whose output goes to
        /// `D:\t\b{n}.output`.
        fn start_task(&mut self, _: &ShellCommand<'_>, _: &str) -> Result<Task, String> {
            let id = format!(
                "b{}",
                self.running.len() + self.ended.len() + self.stops.len() + 1
            );
            self.running.push(id.clone());
            let file = PathBuf::from(format!(r"D:\t\{id}.output"));
            Ok(Task { id, file })
        }

        fn ended_task(&mut self, _: Option<Duration>) -> Option<(String, i32)> {
            if self
                .release
                .as_ref()
                .is_some_and(|release| release.replace(false))
            {
                self.ended.extend(self.running.drain(..));
            }
            self.ended.pop_front().map(|id| (id, self.code))
        }

        fn start_monitor(
            &mut self,
            command: &ShellCommand<'_>,
            id: &str,
            _: &monitor::Shared,
        ) -> Result<Task, String> {
            self.start_task(command, id)
        }

        /// The output file of sub-agent `id` is `D:\t\{id}.output`, in no file system; with
        /// `no_output` it cannot be created.
        fn agent_output(&mut self, id: &str, _: &Path, _: &str) -> Result<PathBuf, String> {
            if self.no_output {
                return Err("Access is denied.".to_owned());
            }
            Ok(PathBuf::from(format!(r"D:\t\{id}.output")))
        }

        /// Stops the running task `id`; `stops` notes every stop asked for.
        fn stop_task(&mut self, id: &str) -> bool {
            self.stops.push(id.to_owned());
            let at = self.running.iter().position(|running| running == id);
            at.map(|at| self.running.remove(at)).is_some()
        }

        /// The file at `path`, its name's case ignored as on Windows.
        fn read(&mut self, path: &Path) -> io::Result<Vec<u8>> {
            self.files
                .iter()
                .find(|(file, _)| permission::same_path(file, path))
                .map(|(_, bytes)| bytes.clone())
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }

        fn open_read(&mut self, path: &Path) -> io::Result<(u64, Box<dyn io::Read>)> {
            let bytes = self.read(path)?;
            Ok((bytes.len() as u64, Box::new(io::Cursor::new(bytes))))
        }

        fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()> {
            self.files.insert(path.to_path_buf(), content.to_owned());
            Ok(())
        }

        fn write_plan(
            &mut self,
            path: &Path,
            content: &[u8],
            replace: Option<PlanFileId>,
        ) -> io::Result<PlanFileId> {
            if replace.is_none() && self.exists(path) {
                return Err(io::ErrorKind::AlreadyExists.into());
            }
            self.write(path, content)?;
            Ok((0, [1; 16]))
        }

        fn plan_entry(&self, path: &Path) -> Option<PlanEntry> {
            if let Some(shared) = self.enter_on_plan_probe.take() {
                judged(&shared).cycle_by_key(Mode::Plan);
            }
            if !self.missing_or_regular_file(path)
                || path.ancestors().skip(1).any(|p| self.files.contains_key(p))
            {
                return None;
            }
            Some(match self.files.get(path) {
                Some(bytes) => PlanEntry::File {
                    id: (0, [1; 16]),
                    empty: bytes.is_empty(),
                },
                None => PlanEntry::Missing,
            })
        }

        fn exists(&self, path: &Path) -> bool {
            if let Some(shared) = self.leave_on_probe.take() {
                judged(&shared).cycle_to(Mode::Default);
            }
            self.files.contains_key(path) || self.is_dir(path)
        }

        fn missing_or_regular_file(&self, path: &Path) -> bool {
            !self.is_dir(path) && self.resolved(path).is_none()
        }

        fn is_dir(&self, path: &Path) -> bool {
            self.folders.iter().any(|folder| folder == path)
        }

        /// The path under a link, with the link's part replaced by where it leads, unless it is
        /// one of the missing paths.
        fn resolved(&self, path: &Path) -> Option<PathBuf> {
            if self.missing.iter().any(|gone| gone == path) {
                return None;
            }
            self.links.iter().find_map(|(link, target)| {
                let rest = path.strip_prefix(link).ok()?;
                Some(target.join(rest))
            })
        }

        fn bash_path(&self, path: &Path, directory: bool) -> Option<PathBuf> {
            if self.unreadable.as_deref() == Some(path) {
                return None;
            }
            let target = self
                .resolved(path)
                .map_or_else(|| path.to_owned(), |p| p.components().collect());
            // The standard test Session starts in this directory even when
            // no file or folder has been added to Memory.
            (!directory || target == Path::new(r"D:\p\ws") || self.is_dir(&target))
                .then_some(target)
        }

        fn find_files(&mut self, _: &FileQuery) -> Result<SearchResult<Found>, String> {
            Ok(SearchResult::complete(Vec::new()))
        }

        fn search(&mut self, _: &LineQuery) -> Result<SearchResult<FileHits>, String> {
            Ok(SearchResult::complete(Vec::new()))
        }

        fn fetch(
            &mut self,
            _: &web_fetch::Fetch<'_>,
            _: Option<&Path>,
            _: &Cancel,
        ) -> web_fetch::Fetched {
            self.page.clone().map_or_else(
                || web_fetch::Fetched::Error("WebFetch is unavailable.".into()),
                web_fetch::Fetched::Page,
            )
        }
    }

    fn places() -> Places {
        Places {
            working: vec![PathBuf::from(r"D:\p\ws")],
            home: None,
        }
    }

    #[test]
    #[cfg(windows)]
    fn plan_collision_keeps_the_other_sessions_bytes() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(Path::new(r"D:\p\profile"), "Plan the marker.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"ours"});
        let write = call("w", "Write", &input.to_string());
        let input = serde_json::json!({"file_path":file});
        let read = call("r", "Read", &input.to_string());
        let input =
            serde_json::json!({"file_path":file, "old_string":"theirs", "new_string":"ours"});
        let edit = call("e", "Edit", &input.to_string());
        assert!(actions.effects.files.is_empty());
        actions
            .effects
            .files
            .insert(file.clone(), b"theirs".to_vec());
        assert!(matches!(actions.check(&read), Check::Ask(_)));
        for change in [&write, &edit] {
            assert!(matches!(actions.check(change), Check::Refuse(..)));
        }
        actions.run(&read, Grant::Rule(Source::Session), &Cancel::default());
        for change in [&write, &edit] {
            assert!(matches!(actions.check(change), Check::Ask(_)));
        }
        assert_eq!(actions.effects.files[&file], b"theirs");
    }

    #[test]
    #[cfg(windows)]
    // plan-ctrlg-and-names-120x40.json grants the Session's own file in these plan cases.
    fn plan_first_write_requires_exclusive_creation() {
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        let scratch = Scratch::new("plan-create");
        let session =
            || Actions::new(Policy::default(), places(), Local::new(|_| None, false)).interactive();
        for tool in ["Write", "Edit"] {
            let mut actions = session();
            actions.set_shell_mode(Mode::Plan);
            actions.prepare_plan(&scratch.0, tool);
            let mut other = session();
            other.judged().plan = actions.judged().plan.clone();
            let file = actions.judged().plan.file().unwrap().to_owned();
            let input = if tool == "Write" {
                serde_json::json!({"file_path":file, "content":"ours"})
            } else {
                serde_json::json!({"file_path":file, "old_string":"", "new_string":"ours"})
            };
            let change = call("w", tool, &input.to_string());
            assert_eq!(actions.check(&change), Check::Run(Grant::PlanFile));
            // Both Sessions checked a free name. The other created it first.
            let input = serde_json::json!({"file_path":file, "content":""});
            let first = call("first", "Write", &input.to_string());
            assert_eq!(other.check(&first), Check::Run(Grant::PlanFile));
            other.run(&first, Grant::PlanFile, &Cancel::default());
            let (_, report) = actions.run(&change, Grant::PlanFile, &Cancel::default());
            assert_eq!(report, Report::Refused);
            assert!(std::fs::read(file).unwrap().is_empty());
        }
    }

    #[test]
    #[cfg(windows)]
    fn plan_replacement_does_not_inherit_ownership() {
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        let scratch = Scratch::new("plan-owner");
        let mut actions =
            Actions::new(Policy::default(), places(), Local::new(|_| None, false)).interactive();
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(&scratch.0, "First.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"original"});
        let write = call("w", "Write", &input.to_string());
        let input = serde_json::json!({"file_path":file});
        let read = call("r", "Read", &input.to_string());
        assert_eq!(actions.check(&write), Check::Run(Grant::PlanFile));
        actions.run(&write, Grant::PlanFile, &Cancel::default());
        assert_eq!(actions.check(&read), Check::Run(Grant::PlanFile));
        let folder = file.parent().unwrap();
        let name = file.file_name().unwrap().to_str().unwrap();
        let read_at = |path: PathBuf| {
            let input = serde_json::json!({"file_path":path});
            call("r", "Read", &input.to_string())
        };
        let alias = folder.join("other").join("..").join(name);
        assert_eq!(actions.check(&read_at(alias)), Check::Run(Grant::PlanFile));
        for other in [
            folder.join(name.to_uppercase()),
            folder.join(format!("{name}.bak")),
            folder.join("other").join(name),
        ] {
            assert!(matches!(actions.check(&read_at(other)), Check::Ask(_)));
        }
        std::fs::rename(&file, file.with_extension("old")).unwrap();
        std::fs::write(&file, "original").unwrap();
        assert!(matches!(actions.check(&read), Check::Ask(_)));
        assert!(matches!(actions.check(&write), Check::Ask(_)));
    }

    #[test]
    #[cfg(windows)]
    fn plan_unresolvable_parent_gets_no_grant() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        actions.set_shell_mode(Mode::Plan);
        let profile = Path::new(r"D:\p\profile");
        actions.prepare_plan(profile, "Plan.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file});
        let read = call("r", "Read", &input.to_string());
        let input = serde_json::json!({"file_path":file, "content":"draft"});
        let write = call("w", "Write", &input.to_string());
        for parent in file.ancestors().skip(1).take(3) {
            actions.effects.files.insert(parent.into(), Vec::new());
            assert!(matches!(actions.check(&write), Check::Ask(_)), "{parent:?}");
            assert!(matches!(actions.check(&read), Check::Ask(_)), "{parent:?}");
            actions.effects.files.clear();
            actions.effects.links.push((parent.into(), parent.into()));
            assert!(matches!(actions.check(&write), Check::Ask(_)), "{parent:?}");
            assert!(matches!(actions.check(&read), Check::Ask(_)), "{parent:?}");
            actions.effects.links.clear();
        }
        assert!(matches!(actions.check(&read), Check::Ask(_)));
        assert_eq!(actions.check(&write), Check::Run(Grant::PlanFile));

        // A missing plans directory must not hide a junction higher up.
        use crate::adapters::output::{profile::tests::Scratch, tools::Local};
        use std::os::windows::process::CommandExt;
        let scratch = Scratch::new("plan-junction");
        let profile = scratch.0.join("profile");
        let target = scratch.0.join("target");
        std::fs::create_dir(&target).unwrap();
        let mut local =
            Actions::new(Policy::default(), places(), Local::new(|_| None, false)).interactive();
        local.set_shell_mode(Mode::Plan);
        local.prepare_plan(&profile, "Plan.");
        let file = local.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"draft"});
        let write = call("w", "Write", &input.to_string());
        assert!(matches!(local.check(&write), Check::Ask(_)));
        let junction = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&profile)
            .arg(&target)
            .creation_flags(0x08000000)
            .output()
            .unwrap();
        assert!(junction.status.success(), "{junction:?}");
        assert!(matches!(local.check(&write), Check::Ask(_)));
        assert!(!target.join("plans").exists());
    }

    /// plan-ctrlg-and-names-120x40, w9-e2-taken. The exception belongs to one Session.
    #[test]
    #[cfg(windows)]
    fn plan_file_permission_is_limited_to_the_active_file() {
        use crate::domain::permission::Kind;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        actions.set_shell_mode(Mode::Plan);
        let profile = Path::new(r"D:\p\profile");
        actions.prepare_plan(profile, "Plan the marker.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let path = file.as_path();
        let write = |path: &Path| {
            let input = serde_json::json!({"file_path":path, "content":"draft"});
            call("w", "Write", &input.to_string())
        };
        actions.effects.files.insert(path.into(), Vec::new());
        let run = Check::Run(Grant::PlanFile);
        assert_eq!(actions.check(&write(path)), run);
        let (result, _) = actions.run(&write(path), Grant::PlanFile, &Cancel::default());
        assert!(result.content.starts_with("File created successfully at:"));
        let edit = serde_json::json!({"file_path":path, "old_string":"draft", "new_string":"plan"});
        let edit = call("e", "Edit", &edit.to_string());
        assert_eq!(actions.check(&edit), run);
        actions.run(&edit, Grant::PlanFile, &Cancel::default());
        assert_eq!(actions.effects.files[path], b"plan");
        let read = serde_json::json!({"file_path":path});
        assert_eq!(actions.check(&call("r", "Read", &read.to_string())), run);
        let sibling = path.with_extension("copy.md");
        assert!(matches!(actions.check(&write(&sibling)), Check::Ask(_)));
        actions.effects.links.push((path.into(), sibling));
        assert!(matches!(actions.check(&write(path)), Check::Ask(_)));
        actions.effects.links.clear();
        actions.prepare_plan(profile, "Next.");
        let instructions = actions.judged().plan_instructions(&[]).unwrap();
        assert!(instructions.contains("existing plan"));
        actions.set_shell_mode(Mode::Default);
        assert!(actions.judged().plan_instructions(&[]).is_none());
        assert!(matches!(actions.check(&write(path)), Check::Ask(_)));
        actions.set_shell_mode(Mode::Plan);
        actions
            .judged()
            .policy
            .add(Kind::Ask, Rule::parse("Edit").unwrap(), Source::Local);
        assert!(matches!(actions.check(&write(path)), Check::Ask(_)));
        actions
            .judged()
            .policy
            .add(Kind::Deny, Rule::parse("Read").unwrap(), Source::Local);
        assert!(matches!(actions.check(&write(path)), Check::Refuse(..)));
        actions.clear_session();
        actions.set_shell_mode(Mode::Plan);
        assert!(actions.judged().plan.file().is_none());
    }

    #[test]
    fn webfetch_cancellation_discards_a_dispatched_helper_summary() {
        let mut effects = Memory {
            page: Some(web_fetch::Page {
                text: "Page contents.".into(),
                saved: String::new(),
                receipt: web_fetch::Receipt {
                    bytes: 14,
                    status: "200 OK".into(),
                },
            }),
            ..Memory::default()
        };
        let policy = Policy::new(&Launch::default(), &[], true);
        let mut actions = Actions::new(policy, places(), &mut effects);
        let fetch = call(
            "toolu_fetch",
            "WebFetch",
            r#"{"url":"https://example.invalid/","prompt":"Read it."}"#,
        );
        let cancel = Cancel::default();
        let (result, report) = actions.run_web_fetch(
            &fetch,
            Grant::Mode,
            &cancel,
            || {},
            |prompt| {
                assert!(prompt.contains("Page contents."));
                assert!(prompt.contains("Request: Read it."));
                cancel.cancel();
                Ok(reply(
                    vec![Content::Text("Late summary.".into())],
                    "end_turn",
                ))
            },
        );
        assert_eq!(report, Report::Rejected);
        assert_eq!(result.tool_use_id, fetch.id);
        assert_eq!(result.outcome, Outcome::NotRun);
        assert_eq!(result.content, REJECTED);
    }

    #[test]
    fn print_batch_records_and_reopens_in_request_order() {
        use crate::domain::journal::{self, Record};
        struct Nested;
        impl Attachments for Nested {
            fn clear_session(&mut self) {}

            fn after_read(&mut self, path: &Path) -> Vec<(PathBuf, String)> {
                vec![(
                    path.with_file_name("AGENTS.md"),
                    "child instructions".into(),
                )]
            }
        }
        let mut memory = Memory::default();
        memory
            .files
            .insert(r"D:\p\ws\child\notes.txt".into(), b"note".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.attach_with(Box::new(Nested));
        let first = call("read", "Read", r#"{"file_path":"child/notes.txt"}"#);
        let second = call("other", "Read", r#"{"file_path":"other.txt"}"#);
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![Content::ToolUse(first), Content::ToolUse(second)],
                "tool_use",
            ),
        ];
        let prompt = Message::User("Read both.".into());
        let mut records = vec![Record::Message(prompt.clone())];
        let mut sent = Vec::new();
        run_turn(
            &mut actions,
            &[prompt],
            &mut |wire| {
                sent = wire.to_vec();
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| Answer::Unanswerable,
            &mut |_| {},
            &Cancel::default(),
            &mut |message| {
                records.push(Record::Message(message.clone()));
                Ok(())
            },
        )
        .unwrap();
        assert!(
            matches!(&sent[2], Message::UserBlocks(b) if matches!(&b[..],
            [Content::ToolResult(a), Content::ToolResult(b), Content::Text(t)]
                if a.tool_use_id == "read" && b.tool_use_id == "other" && t.contains("child instructions"))),
            "{sent:?}"
        );
        assert_eq!(journal::history(&records)[..sent.len()], sent);
        assert_eq!(journal::reopen(records).history[..sent.len()], sent);
    }

    #[test]
    fn clear_releases_child_instructions_for_the_next_read() {
        use crate::adapters::output::instructions::{Loaded, ReadAttachments};
        use crate::adapters::output::profile::tests::Scratch;
        let scratch = Scratch::new("clear-attachments");
        let root = &scratch.0;
        std::fs::create_dir(root.join("child")).unwrap();
        std::fs::write(root.join("child/AGENTS.md"), "Remember this.").unwrap();
        let mut effects = Memory::default();
        let mut actions = Actions::new(
            Policy::default(),
            Places {
                working: vec![root.clone()],
                home: None,
            },
            &mut effects,
        );
        actions.attach_with(Box::new(ReadAttachments::new(root, &Loaded::default())));
        let read = call("read", "Read", r#"{"file_path":"child/notes.txt"}"#);
        let first = actions.after_read(&read);
        assert_eq!(first.len(), 1);
        assert!(actions.after_read(&read).is_empty());
        actions.clear_session();
        assert_eq!(actions.after_read(&read), first);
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
        reply_for("m", content, stop)
    }

    fn reply_for(model: &str, content: Vec<Content>, stop: &str) -> Reply {
        let now = Instant::now();
        let text = content
            .iter()
            .filter_map(|block| match block {
                Content::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        Reply {
            model: model.into(),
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

    #[test]
    fn turn_keys_answer_then_cycle() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let shared = actions.judgement();
        let mut pending = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![
                    Content::ToolUse(call(
                        "first",
                        "Write",
                        r#"{"file_path":"a.txt","content":"a"}"#,
                    )),
                    Content::ToolUse(call(
                        "second",
                        "Write",
                        r#"{"file_path":"b.txt","content":"b"}"#,
                    )),
                ],
                "tool_use",
            ),
        ];
        let mut asked = Vec::new();
        run_turn(
            &mut actions,
            &[],
            &mut |_| Ok(pending.pop().unwrap()),
            &mut |call, q| {
                asked.push(call.id.clone());
                if call.id == "first" {
                    assert_eq!(q.offer, Offer::AcceptEdits);
                    // Both keys reach the shell before the worker receives the answer.
                    let (grant, dir) = judged(&shared).accept(&q.offer);
                    judged(&shared).cycle_to(Mode::Plan);
                    Answer::Granted(grant, dir)
                } else {
                    Answer::No
                }
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(asked, ["first", "second"]);
        assert!(actions.judged().plan.active);
        assert_eq!(memory.files.len(), 1);
    }

    #[test]
    fn turn_keys_manual_plan_path() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(Path::new(r"D:\p\profile"), "Plan.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"ours"});
        let write = call("w", "Write", &input.to_string());
        let Check::Run(automatic) = actions.check(&write) else {
            panic!("expected a plan grant");
        };
        actions
            .effects
            .files
            .insert(file.clone(), b"theirs".to_vec());
        let input = serde_json::json!({"file_path":file});
        let read = call("r", "Read", &input.to_string());
        actions.set_shell_mode(Mode::Default);
        actions.run(&read, Grant::Rule(Source::Session), &Cancel::default());
        let Check::Ask(question) = actions.check(&write) else {
            panic!("expected an outside Write question");
        };
        assert!(matches!(question.offer, Offer::AcceptEditsIn(_)));
        let (manual, _) = actions.judged().accept(&question.offer);
        actions.set_shell_mode(Mode::Plan);
        let (_, report) = actions.run(&write, automatic, &Cancel::default());
        assert_eq!(report, Report::Refused);
        assert_eq!(actions.effects.files[&file], b"theirs");
        let (_, report) = actions.run(&write, manual, &Cancel::default());
        assert!(matches!(report, Report::Ran { .. }), "{report:?}");
        assert_eq!(actions.effects.files[&file], b"ours");
        assert_ne!(automatic, manual);
    }

    #[test]
    fn turn_keys_running_starts_call() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_shell_mode(Mode::AcceptEdits);
        let shared = actions.judgement();
        let mut pending = vec![reply(
            vec![
                Content::ToolUse(call("a", "Write", r#"{"file_path":"a","content":"a"}"#)),
                Content::ToolUse(call("b", "Write", r#"{"file_path":"b","content":"b"}"#)),
            ],
            "tool_use",
        )];
        let mut asked = Vec::new();
        let mut started = Vec::new();
        run_turn(
            &mut actions,
            &[],
            &mut |_| Ok(pending.pop().unwrap()),
            &mut |call, _| {
                asked.push(call.id.clone());
                Answer::No
            },
            &mut |step| {
                if let Step::Running(id) = step {
                    started.push(id.to_owned());
                    judged(&shared).cycle_to(Mode::Plan);
                }
            },
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(started, ["a"]);
        assert_eq!(asked, ["b"]);
        assert_eq!(memory.files.len(), 1);
    }

    #[test]
    fn plan_reminder_reentry_during_exit_probe() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        let profile = PathBuf::from(r"D:\p\profile");
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(&profile, "Plan.");
        actions.set_plan_profile(Some(profile));
        let reminder = actions.judged().plan_instructions(&[]).unwrap();
        actions.judged().cycle_by_key(Mode::Default);
        actions.judged().cycle_by_key(Mode::AcceptEdits);
        actions
            .effects
            .enter_on_plan_probe
            .set(Some(actions.judgement()));
        let messages = [Message::System(reminder), Message::User("Next.".into())];
        run_turn(
            &mut actions,
            &messages,
            &mut |wire| {
                assert_eq!(wire, messages);
                Ok(reply(vec![Content::Text("Done.".into())], "end_turn"))
            },
            &mut |_, _| unreachable!(),
            &mut |_| {},
            &Cancel::default(),
            &mut |message| {
                assert!(!plan::is_exit(message));
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(actions.mode(), Mode::Plan);
    }

    #[test]
    fn turn_keys_recheck_before_dispatch() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_shell_mode(Mode::AcceptEdits);
        // Change mode during the preview, before the last check.
        actions
            .effects
            .leave_on_probe
            .set(Some(actions.judgement()));
        let mut pending = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![Content::ToolUse(call(
                    "w",
                    "Write",
                    r#"{"file_path":"a.txt","content":"a"}"#,
                ))],
                "tool_use",
            ),
        ];
        let turn = run_turn(
            &mut actions,
            &[],
            &mut |_| Ok(pending.pop().unwrap()),
            &mut |_, _| Answer::No,
            &mut |step| assert!(!matches!(step, Step::Running(_))),
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(turn.stopped && memory.files.is_empty());
    }

    #[test]
    // plan-ctrlg-and-names-120x40.json, the Session's plan file.
    fn turn_keys_plan_ownership_during_write() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_shell_mode(Mode::Plan);
        actions.prepare_plan(Path::new(r"D:\p\profile"), "Plan.");
        let file = actions.judged().plan.file().unwrap().to_owned();
        let input = serde_json::json!({"file_path":file, "content":"ours"});
        let write = call("w", "Write", &input.to_string());
        assert_eq!(actions.check(&write), Check::Run(Grant::PlanFile));
        // Once dispatch has started, leaving plan must not skip its path
        // checks, exclusive creation or ownership record.
        actions
            .effects
            .leave_on_probe
            .set(Some(actions.judgement()));
        actions.run(&write, Grant::PlanFile, &Cancel::default());
        assert!(!actions.judged().plan.active);
        actions.set_shell_mode(Mode::Plan);
        assert!(actions.judged().plan.owns(&file));
    }

    #[test]
    fn turn_keys_bash_then_write_one_reply() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory).interactive();
        actions.set_shell_mode(Mode::Plan);
        actions.set_plan_profile(Some(PathBuf::from(r"D:\p\profile")));
        actions.prepare_plan(Path::new(r"D:\p\profile"), "Plan it.");
        actions.set_shell_mode(Mode::AcceptEdits);
        let shared = actions.judgement();
        actions.effects.during_bash = Some(Box::new(move || judged(&shared).cycle_to(Mode::Plan)));
        let mut pending = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![
                    Content::ToolUse(call("b", "Bash", r#"{"command":"mkdir marker"}"#)),
                    Content::ToolUse(call("w", "Write", r#"{"file_path":"a.txt","content":"a"}"#)),
                ],
                "tool_use",
            ),
        ];
        let mut sent = Vec::new();
        let mut asked = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Go.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(pending.pop().unwrap())
            },
            &mut |call, q| {
                asked.push((call.id.clone(), q.offer.clone()));
                Answer::Yes
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(memory.commands, ["mkdir marker"]);
        assert_eq!(asked, [("w".to_owned(), Offer::Nothing)]);
        assert_eq!(memory.files.len(), 1);
        assert_eq!(sent[0], [Message::User("Go.".into())]);
        assert!(
            matches!(&sent[1][..], [.., Message::UserBlocks(results), Message::System(plan)]
            if results.len() == 2 && plan.contains("Create the plan at"))
        );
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
                    Step::Running(_) => "run".to_owned(),
                    Step::Answered(..) => "answered".to_owned(),
                    Step::Loaded(..) => "loaded".to_owned(),
                    Step::Stopped(_) => "stopped".to_owned(),
                    Step::Began(_) => "began".to_owned(),
                    Step::Ended(_) => "ended".to_owned(),
                    Step::TakePrompts(_) => unreachable!("not interactive"),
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

    /// A background command that ends while its Turn runs, as in the parity check's o19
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
        let file = Path::new(r"D:\t\b1.output");
        let notice = bash::notice(bash::NOTICE, "b1", "t1", file, "completed", summary, &[]);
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

    /// A Monitor call `id` for `command`, described as `description`, with the timeout 10000 ms.
    fn monitor_described(id: &str, description: &str, command: &str) -> ToolUse {
        let input = serde_json::json!({"description": description, "timeout_ms": 10000, "command": command});
        call(id, "Monitor", &input.to_string())
    }

    fn monitor(id: &str, command: &str) -> ToolUse {
        monitor_described(id, "m", command)
    }

    /// Runs the Monitor `call` in `actions` and gives its task's ID. The monitor is then held as
    /// started `ago` milliseconds earlier with the timeout `timeout`, so that what it wrote since
    /// is due without a wait.
    fn start_monitor(
        actions: &mut Actions<&mut Memory>,
        call: &ToolUse,
        ago: u64,
        timeout: f64,
    ) -> String {
        let (result, report) = actions.run_monitor(call, Grant::Mode);
        assert!(matches!(report, Report::Ran { shell: None, .. }));
        assert_eq!(result.outcome, Outcome::Ran(None), "no is_error member");
        let started = Instant::now() - Duration::from_millis(ago);
        let held = actions.tasks.last_mut().unwrap();
        assert_eq!(result.content, monitor::started(&held.task.id, 10_000.0));
        held.shell.started = started;
        held.watch = Some(Arc::new(Mutex::new(monitor::Watch::new(started, timeout))));
        held.task.id.clone()
    }

    /// Tells the watch of `actions`' monitor `task` what its command wrote, as the shell that
    /// keeps a command does: each piece with the milliseconds after the monitor's start it was
    /// read at, and when it closed its standard output.
    fn wrote(
        actions: &mut Actions<&mut Memory>,
        task: &str,
        pieces: &[(u64, &str)],
        closed: Option<u64>,
    ) {
        let held = actions.tasks.iter().find(|held| held.task.id == task);
        let held = held.unwrap();
        let started = held.shell.started;
        let at = |ms: u64| started + Duration::from_millis(ms);
        let mut watch = monitor::locked(held.watch.as_ref().unwrap());
        for (ms, piece) in pieces {
            watch.wrote(at(*ms), piece.as_bytes());
        }
        if let Some(closed) = closed {
            watch.shut(at(closed));
        }
    }

    /// Ends the command of `actions`' monitor `task` with the exit code `code`.
    fn exited(actions: &mut Actions<&mut Memory>, task: &str, code: i32) {
        actions.effects.running.retain(|running| running != task);
        actions.effects.ended.push_back(task.to_owned());
        actions.effects.code = code;
    }

    fn notifications(actions: &mut Actions<&mut Memory>) -> Vec<Notification> {
        std::iter::from_fn(|| actions.notification(None)).collect()
    }

    /// Monitor is a deferred tool of print mode's main conversation
    /// (fixtures/background/bg-monitor-print.json: the queue's first call loads it). A deny rule
    /// for the whole Monitor tool takes it away as any tool, and so does one for the whole Bash
    /// tool, with the text of a tool that is not among those available; the interactive shell and
    /// a sub-agent do not have it.
    #[test]
    fn monitor_is_a_deferred_tool_of_print_modes_main_conversation() {
        use crate::domain::permission::Kind;
        let watch = monitor("m1", "echo READONLY");
        let no_such = |more: &str| {
            let text = format!(
                "<tool_use_error>Error: No such tool available: Monitor{more}</tool_use_error>"
            );
            Check::Refuse(ToolResult::not_run("m1", text), Report::Refused)
        };
        let has = |tools: Vec<ToolSpec>| tools.iter().any(|tool| tool.name == "Monitor");
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert!(deferred("Monitor"));
        assert!(!has(actions.offered()), "not before a search loads it");
        assert!(has(actions.listed()));
        assert!(actions.available("Monitor"));
        assert_eq!(actions.check(&watch), Check::Run(Grant::Workspace));
        actions.judged().discovery.loaded.insert("Monitor");
        assert!(has(actions.offered()));

        for (rule, more) in [
            (
                "Monitor",
                ". Monitor is disabled for this session, in subagents as well as here.",
            ),
            (
                "Bash",
                ". Monitor is not among the tools available here. Continue with the tools you \
                 have.",
            ),
        ] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let rule = Rule::parse(rule).unwrap();
            actions.judged().policy.add(Kind::Deny, rule, Source::Local);
            assert!(!has(actions.listed()));
            assert!(!actions.available("Monitor"));
            assert_eq!(actions.check(&watch), no_such(more));
        }

        let mut memory = Memory::default();
        let mut shell = Actions::new(Policy::default(), places(), &mut memory).interactive();
        assert!(!has(shell.listed()));
        assert_eq!(shell.check(&watch), no_such(""));
        let mut memory = Memory::default();
        let mut child = Actions::new(Policy::default(), places(), &mut memory);
        child.judged().agents = agent::Scope::Child(vec!["Bash", "TaskStop"]);
        assert!(!has(child.listed()));
        assert_eq!(child.check(&watch), no_such(""));
        child.judged().agents = agent::Scope::Child(vec!["Bash", "Monitor"]);
        assert!(!actions_offer_monitor(&child));
    }

    fn actions_offer_monitor(actions: &Actions<&mut Memory>) -> bool {
        let judged = actions.judged();
        (judged.offered(true).iter()).any(|tool| tool.name == "Monitor")
            || judged
                .listed(true)
                .iter()
                .any(|tool| tool.name == "Monitor")
    }

    /// Monitor's input is checked before its permission decision, each fault with the
    /// comparator's text in the error wrapper, and a refused input is no denial.
    #[test]
    fn monitor_refuses_an_input_its_schema_refuses_before_any_decision() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_mode(Mode::DontAsk);
        let refused = |text: &str| {
            let text = format!("<tool_use_error>{text}</tool_use_error>");
            Check::Refuse(ToolResult::not_run("m1", text), Report::Refused)
        };
        for (input, text) in [
            (
                r#"{"command":"touch made.txt"}"#,
                "InputValidationError: Monitor failed due to the following issue:\nThe required \
                 parameter `description` is missing",
            ),
            (
                r#"{"description":"m","command":"touch made.txt","ws":{"url":"ws://127.0.0.1:1"}}"#,
                "InputValidationError: [\n  {\n    \"code\": \"custom\",\n    \"path\": [],\n    \
                 \"message\": \"exactly one of command or ws\"\n  }\n]",
            ),
            (
                r#"{"description":"m","command":"touch a\u0007b"}"#,
                BASH_CONTROL_ERROR,
            ),
            (
                r#"{"description":"m","ws":{"url":"ws://127.0.0.1:1"}}"#,
                "Monitor cannot watch a WebSocket in this build. Give a command instead.",
            ),
            (
                r#"{"description":"m","command":7}"#,
                "InputValidationError: Monitor failed due to missing or invalid input",
            ),
        ] {
            assert_eq!(
                actions.check(&call("m1", "Monitor", input)),
                refused(text),
                "{input}"
            );
        }
        // A long first sleep is no fault for a monitor, as it is for a foreground command, and
        // a member the schema does not name is left alone.
        actions.set_mode(Mode::BypassPermissions);
        let sleep = r#"{"description":"m","command":"sleep 60","extra":1}"#;
        let sleep = call("m1", "Monitor", sleep);
        assert_eq!(actions.check(&sleep), Check::Run(Grant::Mode));
        assert!(actions.effects.running.is_empty());
    }

    /// Monitor's permission decision (evidence 7076caf7-8c7c-4ce1-99ef-7b361ea82479 and the
    /// measurement beside it): an ask rule for the whole Monitor tool or the whole Bash tool asks
    /// first; otherwise the decision is Bash's for the command, made with the allow rules for the
    /// whole Monitor tool in the place of those for the whole Bash tool. Where nobody can be
    /// asked, each question has the comparator's text.
    #[test]
    fn monitor_is_decided_as_its_command_with_its_own_rule_in_the_whole_bash_rules_place() {
        use crate::domain::permission::Kind::{self, Allow, Ask as Asks, Deny};
        const ASKED: &str = r#"bash -c "echo ASKED""#;
        const NOT_GRANTED: &str = ", but you haven't granted it yet.";
        fn check(rules: &[(Kind, &str)], mode: Mode, command: &str) -> (Check, Option<String>) {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            actions.set_mode(mode);
            for (kind, rule) in rules {
                let rule = Rule::parse(rule).unwrap();
                actions.judged().policy.add(*kind, rule, Source::Local);
            }
            let check = actions.check(&monitor("m1", command));
            let unanswered = match &check {
                Check::Ask(question) => Some(actions.monitor_unanswered(&question.ask)),
                _ => None,
            };
            assert!(actions.effects.running.is_empty(), "a check starts nothing");
            (check, unanswered)
        }
        let asked =
            |rules: &[(Kind, &str)], command: &str| match check(rules, Mode::Default, command) {
                (Check::Ask(question), Some(text)) => (question.ask, text),
                other => panic!("{rules:?} {command}: {other:?}"),
            };
        let runs = |rules: &[(Kind, &str)], mode, command: &str| match check(rules, mode, command) {
            (Check::Run(grant), _) => grant,
            other => panic!("{rules:?} {command}: {other:?}"),
        };
        let by_rule = Grant::Rule(Source::Local);
        assert_eq!(runs(&[(Allow, "Monitor")], Mode::Default, ASKED), by_rule);
        assert_eq!(
            runs(&[(Allow, "Monitor")], Mode::Default, "echo READONLY"),
            by_rule
        );
        assert_eq!(runs(&[], Mode::Default, "echo READONLY"), Grant::Workspace);
        assert_eq!(
            runs(&[(Allow, "Bash(bash -c *)")], Mode::Default, ASKED),
            Grant::Workspace
        );
        assert_eq!(
            runs(&[], Mode::AcceptEdits, "touch made.txt"),
            Grant::Workspace
        );
        assert_eq!(runs(&[], Mode::BypassPermissions, ASKED), Grant::Mode);
        assert_eq!(
            runs(&[(Allow, "Monitor")], Mode::BypassPermissions, ASKED),
            Grant::Mode
        );
        assert_eq!(
            runs(&[(Allow, "Monitor")], Mode::Default, "touch made.txt"),
            by_rule
        );

        // An allow rule for the whole Bash tool does not let a monitor run.
        for rules in [&[(Allow, "Bash")][..], &[]] {
            let (ask, text) = asked(rules, ASKED);
            assert!(matches!(ask, Ask::Command(_)), "{ask:?}");
            assert_eq!(text, "This command requires approval");
        }
        let (ask, text) = asked(&[(Asks, "Bash(echo *)"), (Allow, "Monitor")], "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            format!("Ryuzi requested permissions to use Bash{NOT_GRANTED}")
        );
        let (ask, text) = asked(&[(Asks, "Bash"), (Allow, "Monitor")], "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            "Monitor runs code as Bash does, and a rule asks before Bash runs."
        );
        // A pattern that covers a tool's name is a rule for the whole tool (measurement
        // server-rules, case p-settings-ask).
        let (ask, text) = asked(&[(Asks, "Ba*"), (Allow, "Monitor")], "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            "Monitor runs code as Bash does, and a rule asks before Bash runs."
        );
        let (ask, text) = asked(&[(Asks, "Mon*"), (Allow, "Bash")], "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            format!("Ryuzi requested permissions to use Monitor{NOT_GRANTED}")
        );
        for rules in [
            &[(Asks, "Monitor"), (Allow, "Bash")][..],
            &[(Asks, "Bash"), (Asks, "Monitor"), (Allow, "Monitor")],
        ] {
            let (ask, text) = asked(rules, "echo X");
            assert_eq!(ask, Ask::Rule);
            assert_eq!(
                text,
                format!("Ryuzi requested permissions to use Monitor{NOT_GRANTED}")
            );
        }
        // A command asked about for a path gets the text the Bash tool gives for that path.
        let (ask, text) = asked(&[], "touch made.txt");
        assert_eq!(text, unanswered_text("Bash", &ask));
        assert!(
            text.starts_with(r"touch in 'D:\p\ws\made.txt' needs approval."),
            "{text}"
        );

        let (denied, _) = check(
            &[(Deny, "Bash(bash -c *)"), (Allow, "Monitor")],
            Mode::Default,
            ASKED,
        );
        let text = format!("Permission to use Bash with command {ASKED} has been denied.");
        assert_eq!(
            denied,
            Check::Refuse(ToolResult::not_run("m1", text), Report::Denied)
        );
        // A rule that asks before the whole Bash tool runs hides no deny rule that matches the
        // command, in no mode (chunk-pttehbb1.js, `He`: `h.behavior==="deny"` is returned).
        for (rules, mode) in [
            (
                &[(Asks, "Bash"), (Deny, "Bash(bash -c *)")][..],
                Mode::Default,
            ),
            (&[(Asks, "Bash"), (Deny, "Bash(bash -c *)")], Mode::DontAsk),
            (
                &[
                    (Asks, "Bash"),
                    (Deny, "Bash(bash -c *)"),
                    (Allow, "Monitor"),
                ],
                Mode::Default,
            ),
        ] {
            let (denied, _) = check(rules, mode, ASKED);
            let text = format!("Permission to use Bash with command {ASKED} has been denied.");
            assert_eq!(
                denied,
                Check::Refuse(ToolResult::not_run("m1", text), Report::Denied),
                "{rules:?} {mode:?}"
            );
        }
        // It asks in the decision's place about a command no rule matches, which Bash's
        // decision passes on without a question of its own (`behavior:"passthrough"`), and
        // about one the decision lets run.
        for rules in [
            &[(Asks, "Bash")][..],
            &[(Asks, "Bash"), (Allow, "Bash")],
            &[(Asks, "Bash"), (Allow, "Bash(bash -c *)")],
            &[(Asks, "Bash"), (Allow, "Monitor")],
        ] {
            let (ask, text) = asked(rules, ASKED);
            assert_eq!(ask, Ask::Rule, "{rules:?}");
            assert_eq!(
                text, "Monitor runs code as Bash does, and a rule asks before Bash runs.",
                "{rules:?}"
            );
        }
        // A question that a rule with content or a path puts stays that question.
        let both = [(Asks, "Bash"), (Asks, "Bash(echo *)"), (Allow, "Monitor")];
        let (ask, text) = asked(&both, "echo X");
        assert_eq!(ask, Ask::Rule);
        assert_eq!(
            text,
            format!("Ryuzi requested permissions to use Bash{NOT_GRANTED}")
        );
        let (ask, text) = asked(&[(Asks, "Bash")], "touch made.txt");
        assert_eq!(text, unanswered_text("Bash", &ask));
        assert!(
            text.starts_with(r"touch in 'D:\p\ws\made.txt' needs approval."),
            "{text}"
        );
        for rules in [&[][..], &[(Asks, "Bash")], &[(Asks, "Monitor")]] {
            let (denied, _) = check(rules, Mode::DontAsk, ASKED);
            let text = denial_text("Monitor", &Denial::DontAsk);
            assert!(text.starts_with("Permission to use Monitor has been denied because"));
            assert_eq!(
                denied,
                Check::ModeDenied(ToolResult::not_run("m1", text)),
                "{rules:?}"
            );
        }
    }

    /// A monitor's start registers its command as a background command with the call's
    /// description; each line it wrote is an event, in order, while it is held as running, and
    /// its end comes last (fixtures/background/bg-monitor-print.json, expected.notifications).
    #[test]
    fn a_monitors_lines_are_events_in_order_and_its_end_comes_last() {
        let command = "for i in 1 2 3; do echo MON_$i; sleep 1; done";
        let watch = monitor("m1", command);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &watch, 5_000, 10_000.0);
        assert_eq!(task, "b1");
        let began = actions.began("m1").unwrap();
        assert_eq!(began.shell.description, "m");
        assert_eq!(began.shell.command, command);
        assert_eq!(
            start_record(&watch, &began, "").to_string(),
            r#"{"taskId":"b1","timeoutMs":10000,"persistent":false}"#
        );
        assert_eq!(notifications(&mut actions), [], "nothing written yet");
        assert!(actions.running());

        let lines = [(0, "MON_1\n"), (1_000, "MON_2\n"), (2_000, "MON_3\n")];
        wrote(&mut actions, "b1", &lines, Some(3_000));
        exited(&mut actions, "b1", 0);
        let told = notifications(&mut actions);
        let [events @ .., last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(events.len(), 3);
        for (event, line) in events.iter().zip(["MON_1", "MON_2", "MON_3"]) {
            let notice = bash::event_notice("b1", "Monitor event: \"m\"", line);
            assert_eq!(event.told, Told::Event);
            assert_eq!(event.notice, notice);
            assert_eq!(event.prompt, bash::notification(&notice));
            assert_eq!(event.ended.running.len(), 1, "still held as running");
        }
        let file = Path::new(r"D:\t\b1.output");
        let summary = "Monitor \"m\" stream ended";
        assert_eq!(last.told, Told::Ended);
        assert_eq!(
            last.notice,
            bash::notice(bash::NOTICE, "b1", "m1", file, "completed", summary, &[])
        );
        assert_eq!((last.summary.as_str(), last.code), (summary, 0));
        assert!(last.ended.running.is_empty());
        assert!(!actions.running());
    }

    /// The lines that waited when a monitor's command ended go into its last notification and
    /// are no event of their own; the notification's status and summary follow the exit code
    /// and whether the command wrote anything, the summary written with entities in the notice
    /// and as it is in the records.
    #[test]
    fn a_monitors_end_carries_the_lines_that_waited_and_says_how_it_ended() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let ended =
            |actions: &mut Actions<&mut Memory>, description: &str, lines: &[(u64, &str)], code| {
                let watch = monitor_described("m1", description, "true");
                let task = start_monitor(actions, &watch, 5_000, 10_000.0);
                wrote(actions, &task, lines, Some(1_000));
                exited(actions, &task, code);
                let told = notifications(actions);
                assert!(!actions.running());
                told
            };
        let told = ended(&mut actions, "m", &[(900, "ASKED\n")], 0);
        let [last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert!(last.notice.ends_with(
            "<status>completed</status>\n<summary>Monitor \"m\" stream ended</summary>\n\
             <event>ASKED</event>\n</task-notification>"
        ));

        let told = ended(
            &mut actions,
            "a<b",
            &[(0, "F<1>\n"), (950, "last & least")],
            3,
        );
        let [event, last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert!(event.notice.ends_with(
            "<summary>Monitor event: \"a&lt;b\"</summary>\n<event>F&lt;1&gt;</event>\n\
             </task-notification>"
        ));
        assert!(last.notice.ends_with(
            "<status>failed</status>\n<summary>Monitor \"a&lt;b\" script failed (exit 3)\
             </summary>\n<event>last &amp; least</event>\n</task-notification>"
        ));
        assert_eq!(last.summary, "Monitor \"a<b\" script failed (exit 3)");
        assert_eq!(last.code, 3);

        let told = ended(&mut actions, "m", &[], 0);
        let [last] = told.as_slice() else {
            panic!("{told:?}");
        };
        let summary = "Monitor \"m\" ended without producing output (exit 0)";
        assert_eq!(last.summary, summary);
        assert!(last.notice.ends_with(&format!(
            "<summary>{summary}</summary>\n</task-notification>"
        )));
    }

    /// At its timeout a monitor sends the lines that wait and one notice, and is stopped through
    /// the shell's own stop, as a TaskStop call stops a command: nothing follows, and it is no
    /// longer held as running.
    #[test]
    fn a_monitor_is_stopped_at_its_timeout_with_one_notice() {
        let watch = monitor("m1", "echo EX_1; sleep 20");
        for (lines, expected) in [
            (
                &[(0, "EX_1\n"), (1_950, "EX_2\npart")][..],
                &[
                    "EX_1",
                    "EX_2",
                    "[Monitor expired after 2s with 2 events delivered. Re-arm it if you still \
                     need the watch.]",
                ][..],
            ),
            (
                &[],
                &[
                    "[Monitor expired after 2s with no events delivered. Re-arm it if you still \
                   need the watch \u{2014} and widen the filter if silence was unexpected.]",
                ],
            ),
        ] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let task = start_monitor(&mut actions, &watch, 2_500, 2_000.0);
            wrote(&mut actions, &task, lines, None);
            let told = notifications(&mut actions);
            let texts: Vec<String> = (expected.iter())
                .map(|text| bash::event_notice("b1", "Monitor event: \"m\"", text))
                .collect();
            assert_eq!(
                told.iter().map(|told| &told.notice).collect::<Vec<_>>(),
                texts.iter().collect::<Vec<_>>()
            );
            let [events @ .., last] = told.as_slice() else {
                panic!("{told:?}");
            };
            assert!(events.iter().all(|event| event.told == Told::Event));
            assert_eq!(last.told, Told::Expired);
            assert_eq!(last.summary, "m", "a stop's records give the description");
            assert!(last.ended.running.is_empty());
            assert_eq!(actions.effects.stops, ["b1"]);
            assert!(!actions.running());
            assert_eq!(actions.notification(None), None);
        }
        // A command that ended before the stop reached it ends by itself.
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &watch, 2_500, 2_000.0);
        wrote(&mut actions, &task, &[(0, "EX_1\n")], Some(1_000));
        exited(&mut actions, &task, 0);
        let told = notifications(&mut actions);
        let kinds: Vec<Told> = told.iter().map(|told| told.told).collect();
        assert_eq!(kinds, [Told::Event, Told::Ended]);
    }

    /// An event taken up while a Turn runs is carried by the Turn's next request, and no end is
    /// told for it: the monitor still runs.
    #[test]
    fn a_monitors_event_within_a_turn_is_sent_with_the_next_request_and_tells_no_end() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(
            &mut actions,
            &monitor("m1", "echo M1; sleep 3"),
            1_000,
            10_000.0,
        );
        wrote(&mut actions, &task, &[(0, "M1\n")], None);
        assert_eq!(actions.ended_now(), []);
        let within = actions.ended_within_turn();
        let [event] = within.as_slice() else {
            panic!("{within:?}");
        };
        assert_eq!(event.told, Told::Event);
        assert!(event.notice.contains("<event>M1</event>"));
        assert!(actions.running());
        assert_eq!(actions.ended_within_turn(), []);

        // Its stop at the timeout is told as an end, once.
        let held = actions.tasks.last_mut().unwrap();
        let sooner = monitor::Watch::new(held.shell.started, 500.0);
        held.watch = Some(Arc::new(Mutex::new(sooner)));
        let ended = actions.ended_now();
        assert_eq!(
            ended.iter().map(|ended| ended.told).collect::<Vec<_>>(),
            [Told::Expired]
        );
        assert_eq!(actions.ended_now(), []);
        assert_eq!(actions.ended_within_turn().len(), 1);
    }

    /// TaskStop ends a monitor as it ends a background command
    /// (fixtures/background/bk-stop-print.json), and nothing is sent for it afterwards; a
    /// sub-agent's call does not reach it.
    #[test]
    fn task_stop_ends_a_monitor_and_nothing_follows() {
        let command = "echo S1; sleep 60";
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &monitor("m1", command), 1_000, 10_000.0);
        let stop = task_stop(r#"{"task_id":"b1"}"#);
        actions.judged().agents = agent::Scope::Child(vec!["Bash", "TaskStop"]);
        assert_eq!(
            actions.check(&stop),
            refused_with("No task found with ID: b1")
        );
        actions.judged().agents = agent::Scope::Disabled;
        assert_eq!(actions.check(&stop), Check::Run(Grant::Mode));
        let (result, _, stopped) = actions.run_stop(&stop, Grant::Mode);
        assert_eq!(result.content, bash::stopped(&task, command));
        let stopped = stopped.unwrap();
        assert_eq!(
            (stopped.call.as_str(), stopped.shell.description.as_str()),
            ("m1", "m")
        );
        assert_eq!(actions.effects.stops, ["b1"]);
        assert!(!actions.running());
        assert_eq!(actions.notification(None), None);
    }

    /// The notice of the event `text` of the monitor `b1`, described as `m`.
    fn monitor_event(text: &str) -> String {
        bash::event_notice("b1", "Monitor event: \"m\"", text)
    }

    /// A monitor whose command writes a line every 300 ms uses its budget up: the next event it
    /// may send comes after the notice of those left out, and once events have been left out
    /// for more than 30 s it is stopped as at its timeout, with the notice of that as its last
    /// event. A command that ended by itself before that stop reached it ends as any other,
    /// without the lines left out.
    #[test]
    fn a_monitor_that_prints_too_fast_tells_what_it_left_out_and_is_stopped() {
        let lines: Vec<(u64, String)> = (0..120).map(|n| (n * 300, format!("L{n}\n"))).collect();
        let lines: Vec<(u64, &str)> = lines.iter().map(|(at, line)| (*at, &**line)).collect();
        let suppressed = |count: usize| {
            monitor_event(&format!(
                "[{count} events suppressed \u{2014} output rate too high. Consider using \
                 TaskStop to restart this monitor with a more selective filter.]"
            ))
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &monitor("m1", "yes"), 40_000, 600_000.0);
        wrote(&mut actions, &task, &lines, None);
        let told = notifications(&mut actions);
        let [events @ .., notice, event, last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert!(events.iter().all(|event| event.told == Told::Event));
        assert_eq!(events[10].notice, monitor_event("L10"));
        assert_eq!(events[11].notice, suppressed(2));
        assert_eq!(events[12].notice, monitor_event("L13"));
        assert_eq!(
            (notice.told, notice.notice.as_str()),
            (Told::Event, suppressed(5).as_str())
        );
        assert_eq!(event.notice, monitor_event("L106"));
        assert_eq!(last.told, Told::Expired);
        assert_eq!(
            last.notice,
            monitor_event(
                "[Monitor stopped \u{2014} too much output (6 events suppressed over 30s). \
                 Restart with a more selective source.]"
            )
        );
        assert_eq!(last.summary, "m");
        assert!(last.ended.running.is_empty());
        assert_eq!(actions.effects.stops, ["b1"]);
        assert!(!actions.running());
        assert_eq!(actions.notification(None), None);

        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &monitor("m1", "yes"), 40_000, 600_000.0);
        wrote(&mut actions, &task, &lines, Some(36_000));
        exited(&mut actions, &task, 0);
        let told = notifications(&mut actions);
        let [events @ .., event, last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert!(events.iter().all(|event| event.told == Told::Event));
        assert_eq!(event.notice, monitor_event("L106"));
        assert_eq!(last.told, Told::Ended);
        assert!(last.notice.ends_with(
            "<status>completed</status>\n<summary>Monitor \"m\" stream ended</summary>\n\
             </task-notification>"
        ));
        assert!(actions.effects.stops.contains(&"b1".to_owned()));
        assert!(!actions.running());
    }

    /// Several monitors run at once: the one whose timeout is reached is stopped and no longer
    /// held, in the middle of the look at all of them, and the other goes on to its own end.
    #[test]
    fn one_of_two_monitors_expires_and_the_other_goes_on() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let short = monitor("m1", "echo A; sleep 20");
        let long = monitor_described("m2", "n", "echo B; sleep 20");
        let first = start_monitor(&mut actions, &short, 5_000, 2_000.0);
        let second = start_monitor(&mut actions, &long, 5_000, 10_000.0);
        assert_eq!((first.as_str(), second.as_str()), ("b1", "b2"));
        wrote(&mut actions, &second, &[(0, "B\n")], None);
        wrote(&mut actions, &first, &[(0, "A\n")], None);
        let told = notifications(&mut actions);
        let seen: Vec<(&str, Told)> = told
            .iter()
            .map(|told| (told.ended.task.id.as_str(), told.told))
            .collect();
        assert_eq!(
            seen,
            [
                ("b1", Told::Event),
                ("b1", Told::Expired),
                ("b2", Told::Event)
            ]
        );
        assert_eq!(told[0].notice, monitor_event("A"));
        assert_eq!(
            told[1].notice,
            monitor_event(
                "[Monitor expired after 2s with 1 event delivered. Re-arm it if you still need \
                 the watch.]"
            )
        );
        let left: Vec<&str> = (told[1].ended.running.iter())
            .map(|shell| shell.id.as_str())
            .collect();
        assert_eq!(left, ["b2"]);
        assert_eq!(
            told[2].notice,
            bash::event_notice("b2", "Monitor event: \"n\"", "B")
        );
        assert_eq!(actions.effects.stops, ["b1"]);
        assert!(actions.running());

        wrote(&mut actions, &second, &[(3_000, "C\n")], Some(3_100));
        exited(&mut actions, &second, 0);
        let told = notifications(&mut actions);
        let [last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(
            (last.told, last.ended.task.id.as_str()),
            (Told::Ended, "b2")
        );
        assert!(last.notice.ends_with(
            "<summary>Monitor \"n\" stream ended</summary>\n<event>C</event>\n\
             </task-notification>"
        ));
        assert_eq!(actions.effects.stops, ["b1"]);
        assert!(!actions.running());
    }

    /// What a monitor's command wrote after the timeout is told nowhere, however late the
    /// Actions look: not with the expiry of a command that still runs, and not with the end of
    /// one that ended by itself before the stop reached it.
    #[test]
    fn a_monitor_tells_nothing_its_command_wrote_after_the_timeout() {
        let lines = [(0, "EX_1\n"), (4_000, "LATE\n")];
        let watch = monitor("m1", "echo EX_1; sleep 4; echo LATE");
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &watch, 8_000, 2_000.0);
        wrote(&mut actions, &task, &lines, None);
        let told = notifications(&mut actions);
        let notices: Vec<&str> = told.iter().map(|told| told.notice.as_str()).collect();
        let expiry = monitor_event(
            "[Monitor expired after 2s with 1 event delivered. Re-arm it if you still need the \
             watch.]",
        );
        assert_eq!(notices, [monitor_event("EX_1").as_str(), expiry.as_str()]);
        assert_eq!(told[1].told, Told::Expired);

        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let task = start_monitor(&mut actions, &watch, 8_000, 2_000.0);
        wrote(&mut actions, &task, &lines, Some(4_000));
        exited(&mut actions, &task, 0);
        let told = notifications(&mut actions);
        let [event, last] = told.as_slice() else {
            panic!("{told:?}");
        };
        assert_eq!(event.notice, monitor_event("EX_1"));
        assert_eq!(last.told, Told::Ended);
        assert!(last
            .notice
            .ends_with("<summary>Monitor \"m\" stream ended</summary>\n</task-notification>"));
        assert!(!told.iter().any(|told| told.notice.contains("LATE")));
    }

    /// Without a shell Monitor is offered nowhere: no list has it, the deferred tools that the
    /// first request announces and that ToolSearch searches are without it, so that a search
    /// neither finds nor loads it, and a call is answered as one for a tool that is disabled.
    #[test]
    fn monitor_is_not_offered_or_found_without_a_shell() {
        let named = |tools: Vec<ToolSpec>| tools.iter().any(|tool| tool.name == "Monitor");
        for no_shell in [false, true] {
            let mut memory = Memory {
                no_shell,
                ..Memory::default()
            };
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            assert_eq!(named(actions.listed()), !no_shell);
            assert_eq!(actions.available("Monitor"), !no_shell);
            let judged = actions.judged();
            let pool = judged.pool();
            assert!(pool.iter().any(|tool| tool.name == "TaskStop"));
            assert_eq!(named(pool), !no_shell);
            let announced = judged.announcement().unwrap();
            assert_eq!(
                announced.lines().any(|line| line == "Monitor"),
                !no_shell,
                "{announced}"
            );
            let found = judged
                .search(&search_call("select:Monitor"), !no_shell, "")
                .unwrap();
            assert_eq!(found.names.contains(&"Monitor"), !no_shell);
            if no_shell {
                assert_eq!(found.text, "No matching deferred tools found");
            }
            drop(judged);
            if no_shell {
                let text = "<tool_use_error>Error: No such tool available: Monitor. Monitor is \
                            disabled for this session, in subagents as well as here.\
                            </tool_use_error>";
                assert_eq!(
                    actions.check(&monitor("m1", "echo READONLY")),
                    Check::Refuse(ToolResult::not_run("m1", text), Report::Refused)
                );
            }
        }
    }

    /// Starts `count` background commands in `actions`, the `n`th described as `Task {n}`.
    fn start_background(actions: &mut Actions<&mut Memory>, count: usize) {
        for n in 1..=count {
            let input = format!(
                r#"{{"command":"sleep {n}","description":"Task {n}","run_in_background":true}}"#
            );
            let start = call(&format!("start{n}"), "Bash", &input);
            let (result, _) = actions.run(&start, Grant::Mode, &Cancel::default());
            assert!(result.content.starts_with("Command running in background"));
        }
    }

    fn task_stop(input: &str) -> ToolUse {
        call("stop", "TaskStop", input)
    }

    fn refused_with(text: &str) -> Check {
        Check::Refuse(
            ToolResult::not_run("stop", format!("<tool_use_error>{text}</tool_use_error>")),
            Report::Refused,
        )
    }

    /// TaskStop reaches only a command this Session's main conversation started and still holds,
    /// by the ID its Bash result gave, under task_id or the deprecated shell_id
    /// (fixtures/background/bk-stop-print.json, bk-stop-shellid-print.json), and ends it through
    /// the shell's own stop. An invented ID, another Session's task, a sub-agent's task, a call
    /// from a sub-agent and a task stopped already ask for no stop at all
    /// (fixtures/background/bg-unknown-stop-print.json).
    #[test]
    fn task_stop_reaches_only_the_sessions_own_held_commands() {
        let mut other = Memory::default();
        let mut second = Actions::new(Policy::default(), places(), &mut other);
        start_background(&mut second, 2);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        start_background(&mut actions, 1);
        for id in ["b2", "bunknown1", "B1", " b1"] {
            let stop = task_stop(&format!(r#"{{"task_id":"{id}"}}"#));
            let not_found = format!("No task found with ID: {id}");
            assert_eq!(actions.check(&stop), refused_with(&not_found), "{id}");
            let (result, report, stopped) = actions.run_stop(&stop, Grant::Mode);
            assert_eq!(
                result.content,
                format!("<tool_use_error>{not_found}</tool_use_error>")
            );
            assert_eq!((report, stopped.is_none()), (Report::Refused, true));
        }
        assert!(actions.effects.stops.is_empty(), "nothing was stopped");
        assert_eq!(second.effects.running, ["b1", "b2"]);
        assert!(second.effects.stops.is_empty());

        // A sub-agent's command, and any call from a sub-agent, reach nothing.
        actions.judged().agents = agent::Scope::Child(vec!["Bash", "TaskStop"]);
        start_background(&mut actions, 1);
        let from_agent = task_stop(r#"{"task_id":"b1"}"#);
        assert_eq!(
            actions.check(&from_agent),
            refused_with("No task found with ID: b1")
        );
        actions.judged().agents = agent::Scope::Disabled;
        let agents = task_stop(r#"{"task_id":"b2"}"#);
        assert_eq!(
            actions.check(&agents),
            refused_with("No task found with ID: b2")
        );
        assert!(actions.effects.stops.is_empty());

        for (input, id) in [
            (r#"{"task_id":"b1"}"#, "b1"),
            (r#"{"shell_id":"b2"}"#, "b2"),
        ] {
            let stop = task_stop(input);
            if id == "b2" {
                // Held as the main conversation's now, to show the deprecated spelling.
                actions.tasks.iter_mut().for_each(|task| task.agent = false);
            }
            assert_eq!(actions.check(&stop), Check::Run(Grant::Mode), "{input}");
            let (result, report, stopped) = actions.run_stop(&stop, Grant::Mode);
            assert_eq!(result.content, bash::stopped(id, "sleep 1"));
            assert_eq!(result.outcome, Outcome::Ran(None), "no is_error member");
            assert!(matches!(report, Report::Ran { shell: None, .. }));
            let stopped = stopped.unwrap();
            assert_eq!(stopped.task.id, id);
            assert_eq!(
                stopped.task.file,
                PathBuf::from(format!(r"D:\t\{id}.output"))
            );
            assert_eq!(stopped.call, "start1");
            assert_eq!(stopped.shell.description, "Task 1");
            assert_eq!(
                stopped
                    .running
                    .iter()
                    .map(|s| s.id.as_str())
                    .collect::<Vec<_>>(),
                match id {
                    "b1" => vec!["b2"],
                    _ => vec![],
                }
            );
        }
        assert_eq!(actions.effects.stops, ["b1", "b2"]);
        assert!(!actions.running());
        // A stopped command sends no notification, and a second stop finds no task.
        assert_eq!(actions.notification(None), None);
        let again = task_stop(r#"{"task_id":"b1"}"#);
        assert_eq!(
            actions.check(&again),
            refused_with("No task found with ID: b1")
        );
        assert_eq!(actions.effects.stops, ["b1", "b2"]);
    }

    /// TaskStop's input checks come before its permission decision: an empty input is refused
    /// as missing task_id (fixtures/background/background-task-stop-print.json, bs-stop-empty),
    /// an input its schema refuses as invalid. It runs without a question unless an ask rule
    /// names it; dontAsk then denies it, and a deny rule takes it out of the tools offered.
    #[test]
    fn task_stop_checks_its_input_then_follows_the_rules_that_name_it() {
        use crate::domain::permission::Kind;
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        start_background(&mut actions, 1);
        for input in ["{}", r#"{"task_id":""}"#] {
            assert_eq!(
                actions.check(&task_stop(input)),
                refused_with("Missing required parameter: task_id"),
                "{input}"
            );
        }
        let invalid = "InputValidationError: TaskStop failed due to missing or invalid input";
        for input in [
            r#"{"task_id":1}"#,
            r#"{"task_id":"b1","pid":4}"#,
            r#"{"shell_id":null}"#,
        ] {
            assert_eq!(
                actions.check(&task_stop(input)),
                refused_with(invalid),
                "{input}"
            );
        }
        let stop = task_stop(r#"{"task_id":"b1"}"#);
        actions
            .judged()
            .policy
            .add(Kind::Ask, Rule::parse("TaskStop").unwrap(), Source::Local);
        assert!(matches!(
            actions.check(&stop),
            Check::Ask(Question { ask: Ask::Rule, .. })
        ));
        actions.set_mode(Mode::DontAsk);
        assert!(matches!(actions.check(&stop), Check::ModeDenied(_)));
        actions
            .judged()
            .policy
            .add(Kind::Deny, Rule::parse("TaskStop").unwrap(), Source::Local);
        assert!(!actions.offered().iter().any(|tool| tool.name == "TaskStop"));
        assert!(matches!(
            actions.check(&stop),
            Check::Refuse(result, Report::Refused) if result.content.contains("No such tool available: TaskStop")
        ));
        assert!(actions.effects.stops.is_empty());
        assert!(actions.running());
    }

    /// A Turn's TaskStop calls: the stop is reported before the call's answer, the journal keeps
    /// the stopped command's object or the error's text (fixtures/background/bk-stop-print.json,
    /// bg-unknown-stop-print.json and background-task-stop-print.json, the journals), and the
    /// stopped command's end is sent in no later request.
    #[test]
    fn a_turns_task_stop_reports_the_stop_before_its_answer_and_journals_it() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let start = call(
            "t1",
            "Bash",
            r#"{"command":"for i in 1 2 3; do sleep 1; done","description":"BK_TICKS",
                "run_in_background":true}"#,
        );
        let calls = [
            start,
            task_stop("{}"),
            task_stop(r#"{"task_id":"bgunknown01"}"#),
            task_stop(r#"{"task_id":"b1"}"#),
        ];
        let mut replies = calls
            .iter()
            .map(|call| reply(vec![Content::ToolUse(call.clone())], "tool_use"))
            .chain([reply(vec![Content::Text("Stopped.".into())], "end_turn")])
            .collect::<std::collections::VecDeque<_>>();
        let mut sent = Vec::new();
        let mut steps = Vec::new();
        let mut journal = Vec::new();
        run_with_hooks(
            &mut actions,
            &[Message::User("Start it and stop it.".into())],
            &mut |request| {
                if let TurnRequest::Conversation(messages, ..) = request {
                    sent.push(messages.to_vec());
                }
                Ok(replies.pop_front().unwrap())
            },
            &mut |_, _| panic!("nothing is asked"),
            &mut |step, _| {
                steps.push(match step {
                    Step::Stopped(stopped) => format!("stopped {}", stopped.task.id),
                    Step::Answered(call, ..) => format!("answered {}", call.id),
                    _ => return,
                })
            },
            &Cancel::default(),
            &mut |_, detail| {
                if let Some(RecordDetail::Tool(super::super::session::ToolRecord::Stop(used))) =
                    detail
                {
                    journal.push(used);
                }
                Ok(())
            },
            &mut |_, _, _| None,
        )
        .unwrap();
        assert_eq!(
            steps,
            [
                "answered t1",
                "answered stop",
                "answered stop",
                "stopped b1",
                "answered stop"
            ]
        );
        let command = "for i in 1 2 3; do sleep 1; done";
        assert_eq!(
            journal,
            [
                serde_json::json!("Error: Missing required parameter: task_id"),
                serde_json::json!("Error: No task found with ID: bgunknown01"),
                serde_json::json!({"message":format!("Successfully stopped task: b1 ({command})"),
                    "task_id":"b1","task_type":"local_bash","command":command}),
            ]
        );
        assert_eq!(actions.effects.stops, ["b1"]);
        assert_eq!(sent.len(), 5);
        let last = sent.last().unwrap();
        assert!(matches!(last.last(), Some(Message::UserBlocks(_))));
        assert!(!format!("{last:?}").contains("task-notification"));
        assert!(!actions.running());
    }

    /// A TaskStop for a command that has ended, its end not yet taken up by the Turn, finds no
    /// task before its permission decision: under an ask rule naming TaskStop it gets the error
    /// that no task has its ID, with no question and no denial
    /// (fixtures/background/bk-stop-ended-print.json), and the command's notification still comes
    /// with the Turn's next request, after the round's results.
    #[test]
    fn a_task_stop_for_an_ended_command_finds_no_task_and_its_notification_still_comes() {
        use crate::domain::permission::Kind;
        let launch = Launch {
            allow: vec![Rule::parse("Bash").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        actions
            .judged()
            .policy
            .add(Kind::Ask, Rule::parse("TaskStop").unwrap(), Source::Local);
        let start = call(
            "t1",
            "Bash",
            r#"{"command":"sleep 1","description":"BK_QUICK","run_in_background":true}"#,
        );
        // The background command ends while this one runs (Memory::bash), in the stop's round.
        let quick = call("t2", "Bash", r#"{"command":"true"}"#);
        let mut replies = [
            reply(vec![Content::ToolUse(start)], "tool_use"),
            reply(
                vec![
                    Content::ToolUse(quick),
                    Content::ToolUse(task_stop(r#"{"task_id":"b1"}"#)),
                ],
                "tool_use",
            ),
            reply(vec![Content::Text("Done.".into())], "end_turn"),
        ]
        .into_iter()
        .collect::<std::collections::VecDeque<_>>();
        let mut sent = Vec::new();
        let turn = run_with_hooks(
            &mut actions,
            &[Message::User("Start it, then stop it.".into())],
            &mut |request| {
                if let TurnRequest::Conversation(messages, ..) = request {
                    sent.push(messages.to_vec());
                }
                Ok(replies.pop_front().unwrap())
            },
            &mut |_, _| panic!("nothing is asked"),
            &mut |_, _| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert!(turn.denials.is_empty());
        assert!(actions.effects.stops.is_empty());
        assert_eq!(sent.len(), 3);
        let last = sent.last().unwrap();
        let [.., Message::UserBlocks(results), Message::System(notice)] = last.as_slice() else {
            panic!("the round's results, then the notification: {last:?}");
        };
        assert_eq!(
            results.last(),
            Some(&Content::ToolResult(ToolResult::not_run(
                "stop",
                "<tool_use_error>No task found with ID: b1</tool_use_error>"
            )))
        );
        assert!(notice.contains("<task-id>b1</task-id>\n<tool-use-id>t1</tool-use-id>"));
        assert!(notice.contains("Background command \"BK_QUICK\" completed (exit code 0)"));
        assert!(!actions.running());
        assert_eq!(actions.notification(None), None);
    }

    /// A background command that ends after the last event of the reply that holds a TaskStop
    /// call for it, before the call's check, whose lookup takes its end up: the end is told once,
    /// before the call's answer, as the recording's task records all precede the TaskStop user
    /// record (fixtures/background/bk-stop-ended-print.json,
    /// stdout.taskRecordsRelativeToTaskStopUser), also when a later call of the batch is refused
    /// by the user and the Turn stops there; otherwise its notice still comes with the next
    /// request.
    #[test]
    fn an_end_a_task_stops_lookup_takes_up_is_told_once_before_its_answer() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash(sleep 1)").unwrap()],
            ..Launch::default()
        };
        for stops in [false, true] {
            let release = std::rc::Rc::new(std::cell::Cell::new(false));
            let mut memory = Memory {
                release: Some(release.clone()),
                ..Memory::default()
            };
            let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
            let start = call(
                "t1",
                "Bash",
                r#"{"command":"sleep 1","description":"BK_QUICK","run_in_background":true}"#,
            );
            let mut batch = vec![Content::ToolUse(task_stop(r#"{"task_id":"b1"}"#))];
            if stops {
                batch.push(Content::ToolUse(call(
                    "t3",
                    "Bash",
                    r#"{"command":"mkdir asked"}"#,
                )));
            }
            let mut replies = [
                reply(vec![Content::ToolUse(start)], "tool_use"),
                reply(batch, "tool_use"),
                reply(vec![Content::Text("Done.".into())], "end_turn"),
            ]
            .into_iter()
            .collect::<std::collections::VecDeque<_>>();
            let mut sent = Vec::new();
            let mut steps = Vec::new();
            let turn = run_with_hooks(
                &mut actions,
                &[Message::User("Start it, then stop it.".into())],
                &mut |request| {
                    if let TurnRequest::Conversation(messages, ..) = request {
                        sent.push(messages.to_vec());
                    }
                    let next = replies.pop_front().unwrap();
                    // The command ends once the TaskStop call's reply has come.
                    release.set(replies.len() == 1);
                    Ok(next)
                },
                &mut |_, _| Answer::No,
                &mut |step, _| {
                    steps.push(match step {
                        Step::Began(began) => format!("began {}", began.task.id),
                        Step::Ended(ended) => format!("ended {}", ended.ended.task.id),
                        Step::Answered(call, ..) => format!("answered {}", call.id),
                        _ => return,
                    })
                },
                &Cancel::default(),
                &mut |_, _| Ok(()),
                &mut |_, _, _| None,
            )
            .unwrap();
            let mut expected = vec!["began b1", "answered t1", "ended b1", "answered stop"];
            if stops {
                expected.push("answered t3");
            }
            assert_eq!(steps, expected, "stops: {stops}");
            assert!(actions.effects.stops.is_empty());
            assert_eq!(turn.stopped, stops);
            assert_eq!(sent.len(), if stops { 2 } else { 3 });
            if !stops {
                let last = sent.last().unwrap();
                let [.., Message::UserBlocks(_), Message::System(notice)] = last.as_slice() else {
                    panic!("the round's results, then the notification: {last:?}");
                };
                assert!(notice.contains("<task-id>b1</task-id>"));
                assert!(!actions.running());
            }
        }
    }

    /// In the interactive shell the end a TaskStop's lookup took up waits in the queue after the
    /// Turn: no command runs, a notification is still to come, and leaving the Session drops it,
    /// so that none is delivered into the next Session.
    #[test]
    fn leaving_the_session_drops_a_queued_notification() {
        let launch = Launch {
            allow: vec![Rule::parse("Bash").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions =
            Actions::new(Policy::new(&launch, &[], true), places(), &mut memory).interactive();
        let start = call(
            "t1",
            "Bash",
            r#"{"command":"sleep 1","description":"BK_QUICK","run_in_background":true}"#,
        );
        // The background command ends while this one runs (Memory::bash), in the stop's round.
        let quick = call("t2", "Bash", r#"{"command":"true"}"#);
        let mut replies = [
            reply(vec![Content::ToolUse(start)], "tool_use"),
            reply(
                vec![
                    Content::ToolUse(quick),
                    Content::ToolUse(task_stop(r#"{"task_id":"b1"}"#)),
                ],
                "tool_use",
            ),
            reply(vec![Content::Text("Done.".into())], "end_turn"),
        ]
        .into_iter()
        .collect::<std::collections::VecDeque<_>>();
        run_with_hooks(
            &mut actions,
            &[Message::User("Start it, then stop it.".into())],
            &mut |_| Ok(replies.pop_front().unwrap()),
            &mut |_, _| panic!("nothing is asked"),
            &mut |_, _| {},
            &Cancel::default(),
            &mut |_, _| Ok(()),
            &mut |_, _, _| None,
        )
        .unwrap();
        assert!(actions.effects.stops.is_empty());
        assert_eq!(actions.shell_count(), 0);
        assert!(actions.running());
        actions.leave_session();
        assert!(!actions.running());
        assert_eq!(actions.notification(None), None);
    }

    /// r-home-unset has a Windows profile but no explicit HOME for Bash.
    #[test]
    fn bash_shapes_home_unset() {
        let mut memory = Memory::default();
        let mut places = places();
        places.home = Some(PathBuf::from(r"D:\p"));
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let bash = call("t1", "Bash", r#"{"command":"echo $HOME"}"#);
        assert_eq!(actions.check(&bash), Check::Run(Grant::Workspace));
    }

    /// The Bash command refinement in chunk-apeq4vjx.js uses iH from chunk-aesextkh.js.
    #[test]
    fn bash_control_characters_are_refused_before_permission() {
        let mut memory = Memory::default();
        let launch = Launch {
            mode: Some(Mode::BypassPermissions),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let mut bash = call("t1", "Bash", r#"{"run_in_background":true}"#);
        for c in ['\t', '\n', ' ', '~', '\u{a0}', 'é'] {
            bash.input
                .insert("command".into(), Value::String(format!("echo {c}x")));
            assert_eq!(actions.check(&bash), Check::Run(Grant::Mode), "{c:?}");
        }
        for c in [
            '\0', '\x08', '\x0b', '\x0c', '\r', '\x1f', '\x7f', '\u{80}', '\u{9f}',
        ] {
            bash.input
                .insert("command".into(), Value::String(format!("echo {c}x")));
            let check = actions.check(&bash);
            assert!(
                matches!(&check, Check::Refuse(result, Report::Refused)
                    if result.content.contains("command contains control characters that would be hidden in the approval dialog")),
                "{c:?} {check:?}"
            );
        }
    }

    /// A Bash call that needs approval in print mode: denied with the needs-approval text, the
    /// next request carries the tool_use and its result, and the Turn's reply is the second's.
    #[test]
    #[cfg(windows)]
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
    /// with the comparator's outside text (probe evidence e55720c8-0424-42ce-83e0-e30a2cce3910,
    /// q16), and its prompt offers the folder that holds the path
    /// (fixtures/authorization/grant-outside-and-repeat-120x40.json).
    #[test]
    #[cfg(windows)]
    fn a_path_outside_the_working_directories_gets_the_outside_text() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let rm = call("t1", "Bash", r#"{"command": "rm ../outside.txt"}"#);
        let Check::Ask(question) = actions.check(&rm) else {
            panic!("rm outside needs approval")
        };
        assert_eq!(question.offer, Offer::Directory(PathBuf::from(r"D:\p")));
        assert_eq!(
            unanswered_text("Bash", &question.ask),
            r"rm in 'D:\p\outside.txt' needs approval. The path is outside the working directories for this session ('D:\p\ws'). Allowing runs the command as written."
        );
        let two = Ask::ShellOutside {
            command: "mkdir".into(),
            path: PathBuf::from(r"D:\q\made"),
            shown: "/d/q/made".into(),
            working: vec![PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\ws\m")],
        };
        assert_eq!(
            unanswered_text("Bash", &two),
            r"mkdir in '/d/q/made' needs approval. The path is outside the working directories for this session ('D:\p\ws', 'D:\p\ws\m'). Allowing runs the command as written."
        );
        // fixtures/settings/add-dir-120x40-and-print.json, print-default-mode.
        let inside = Ask::ShellPath {
            command: "mkdir".into(),
            path: PathBuf::from(r"D:\p\extraA\c09-sub"),
            shown: "/d/p/extraA/c09-sub".into(),
            working: vec![PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\extraA")],
        };
        assert_eq!(
            unanswered_text("Bash", &inside),
            r"mkdir in '/d/p/extraA/c09-sub' needs approval. The path is inside the working directories for this session ('D:\p\ws', 'D:\p\extraA'), and Ryuzi asks before a shell command creates, changes or removes files there."
        );
    }

    /// A cp with an option is denied in print mode with the comparator's text for it, and its
    /// prompt offers the rule for the command's first word, which does not keep the next one
    /// from asking (comparator runs of 2026-12-14, ticket 34's second comment of that date: the
    /// text in print mode with `Bash(cp *)` and without a rule; in the prompt, the second choice
    /// "Yes, and don’t ask again for: cp *" saves `Bash(cp *)` to the local settings and the
    /// same command is asked about again).
    #[test]
    #[cfg(windows)]
    fn a_cp_with_an_option_gets_the_flags_text_and_the_first_word_rule() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let cp = call(
            "t1",
            "Bash",
            r#"{"command": "cp --target-directory=.. a.txt"}"#,
        );
        let Check::Ask(question) = actions.check(&cp) else {
            panic!("cp with an option needs approval")
        };
        assert_eq!(question.ask, Ask::ShellFlags("cp".into()));
        assert_eq!(
            question.offer,
            Offer::Rule(Rule::parse("Bash(cp *)").unwrap())
        );
        assert_eq!(
            unanswered_text("Bash", &question.ask),
            "cp with flags requires manual approval to ensure path safety. For security, Ryuzi cannot automatically validate cp commands that use flags, as some flags like --target-directory=PATH can bypass path validation."
        );
        let launch = Launch {
            allow: vec![Rule::parse("Bash(cp *)").unwrap()],
            ..Launch::default()
        };
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        assert!(matches!(actions.check(&cp), Check::Ask(_)));
    }

    // MEASURED/outside-forms.md, print mode on 2026-12-15.
    #[cfg(windows)]
    mod bash_outside {
        use super::*;

        mod measured;

        fn memory() -> Memory {
            Memory {
                files: HashMap::from([
                    (PathBuf::from(r"D:\p\outside-note.txt"), b"amber".to_vec()),
                    (PathBuf::from(r"D:\p\ws\inside.txt"), Vec::new()),
                ]),
                folders: vec![PathBuf::from(r"D:\p"), PathBuf::from(r"D:\p\ws")],
                ..Memory::default()
            }
        }

        fn check(
            command: &str,
            rules: &str,
            mode: Mode,
            places: Places,
            memory: &mut Memory,
        ) -> Check {
            let launch = Launch {
                mode: Some(mode),
                allow: Rule::list(rules),
                ..Launch::default()
            };
            let mut actions = Actions::new(Policy::new(&launch, &[], true), places, memory);
            let input = serde_json::json!({"command": command});
            actions.check(&call("t1", "Bash", &input.to_string()))
        }

        fn refused(command: &str, rules: &str, text: &str) {
            refused_in(command, rules, Mode::Default, text);
        }

        fn refused_in(command: &str, rules: &str, mode: Mode, text: &str) {
            let decision = check(command, rules, mode, places(), &mut memory());
            let Check::Ask(question) = decision else {
                panic!("{command}: {decision:?}");
            };
            assert_eq!(unanswered_text("Bash", &question.ask), text);
        }

        fn blocked(subject: &str, action: &str) -> String {
            format!(
                "{subject} was blocked. For security, Ryuzi may only {action} the allowed working \
                 directories for this session: 'D:\\p\\ws'."
            )
        }

        fn cat_text() -> String {
            blocked(r"cat in 'D:\p\outside-note.txt'", "concatenate files from")
        }

        #[test]
        fn control() {
            refused("cat ../outside-note.txt", "Bash(cat *)", &cat_text());
        }

        #[test]
        fn missing() {
            refused(
                "cat ../missing-note.txt",
                "Bash(cat *)",
                &blocked(r"cat in 'D:\p\missing-note.txt'", "concatenate files from"),
            );
        }

        #[test]
        fn quoted() {
            refused("cat \"../outside-note.txt\"", "Bash(cat *)", &cat_text());
        }

        #[test]
        fn absolute() {
            refused(
                "cat /d/p/outside-note.txt",
                "Bash(cat *)",
                &blocked(r"cat in '/d/p/outside-note.txt'", "concatenate files from"),
            );
        }

        #[test]
        fn flag() {
            refused("cat -n ../outside-note.txt", "Bash(cat *)", &cat_text());
        }

        #[test]
        fn two() {
            refused(
                "cat inside.txt ../outside-note.txt",
                "Bash(cat *)",
                &cat_text(),
            );
        }

        #[test]
        fn head() {
            refused(
                "head -n 1 ../outside-note.txt",
                "Bash(head *)",
                &blocked(
                    r"head in 'D:\p\outside-note.txt'",
                    "read the beginning of files from",
                ),
            );
        }

        #[test]
        fn tail() {
            refused(
                "tail -n 1 ../outside-note.txt",
                "Bash(tail *)",
                &blocked(
                    r"tail in 'D:\p\outside-note.txt'",
                    "read the end of files from",
                ),
            );
        }

        #[test]
        fn grep() {
            refused(
                "grep amber ../outside-note.txt",
                "Bash(grep *)",
                &blocked(
                    r"grep in 'D:\p\outside-note.txt'",
                    "search for patterns in files from",
                ),
            );
        }

        #[test]
        fn wc() {
            refused(
                "wc -l ../outside-note.txt",
                "Bash(wc *)",
                &blocked(
                    r"wc in 'D:\p\outside-note.txt'",
                    "count lines/words/bytes in files from",
                ),
            );
        }

        #[test]
        fn lsdir() {
            refused(
                "ls ..",
                "Bash(ls *)",
                &blocked(r"ls in 'D:\p'", "list files in"),
            );
        }

        #[test]
        fn pipe() {
            refused(
                "cat ../outside-note.txt | head -n 1",
                "Bash(cat *), Bash(head *)",
                "This Bash command contains multiple operations. The following part requires \
                 approval: cat ../outside-note.txt",
            );
        }

        #[test]
        fn redirect() {
            refused(
                "cat < ../outside-note.txt",
                "Bash(cat *)",
                &blocked(
                    r"Input redirection from 'D:\p\outside-note.txt'",
                    "read files in",
                ),
            );
        }

        #[test]
        fn cd() {
            refused(
                "cd .. && cat outside-note.txt",
                "Bash(cd *), Bash(cat *)",
                &blocked(r"cd in 'D:\p'", "change directories to"),
            );
        }

        #[test]
        fn exact() {
            refused(
                "cat ../outside-note.txt",
                "Bash(cat ../outside-note.txt)",
                &cat_text(),
            );
        }

        #[test]
        fn legacy() {
            refused("cat ../outside-note.txt", "Bash(cat:*)", &cat_text());
        }

        #[test]
        fn accept() {
            refused_in(
                "cat ../outside-note.txt",
                "Bash(cat *)",
                Mode::AcceptEdits,
                &cat_text(),
            );
        }

        #[test]
        fn added_alias() {
            let mut memory = memory();
            let added = PathBuf::from(r"D:\p\added");
            let alias = PathBuf::from(r"D:\p\alias");
            memory.folders.extend([alias.clone(), added.clone()]);
            memory.links.push((alias.clone(), added));
            let mut dirs = places();
            dirs.add(alias);
            assert_eq!(
                check(
                    "ls ../added",
                    "Bash(ls *)",
                    Mode::Default,
                    dirs,
                    &mut memory
                ),
                Check::Run(Grant::Rule(Source::CliArg))
            );
        }

        #[test]
        fn unresolved_directory() {
            // REVIEW-2.md, unresolved additional directory. Rule 4 explicitly
            // withdraws round 2's grant even for an unrelated invalid root.
            let mut dirs = places();
            dirs.add(PathBuf::from(r"D:\gone"));
            assert!(matches!(
                check(
                    "cat ../outside-note.txt",
                    "Bash(cat *)",
                    Mode::Default,
                    dirs,
                    &mut memory()
                ),
                Check::Ask(Question {
                    ask: Ask::ShellOutside { .. },
                    ..
                })
            ));
        }

        #[test]
        fn missing_without_rule() {
            // MEASURED/outside-forms.md (missing) and outside-links.md
            // (norule-outside-head): absence of a grant does not skip the check.
            refused(
                "cat ../missing-note.txt",
                "",
                &blocked(r"cat in 'D:\p\missing-note.txt'", "concatenate files from"),
            );
        }

        #[test]
        fn linked_root() {
            // MEASURED/outside-links.md: resolve both sides of the check.
            let mut memory = memory();
            memory.folders.push(PathBuf::from(r"D:\q\ws"));
            memory
                .links
                .push((PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\q\ws")));
            assert!(matches!(
                check(
                    "cat ../outside-note.txt",
                    "Bash(cat *)",
                    Mode::Default,
                    places(),
                    &mut memory
                ),
                Check::Ask(Question { ask: Ask::ShellOutside { shown, .. }, .. }) if shown == r"D:\q\outside-note.txt"
            ));
        }

        #[test]
        fn plan_mode() {
            assert_eq!(
                check(
                    "cat ../outside-note.txt",
                    "Bash(cat *)",
                    Mode::Plan,
                    places(),
                    &mut memory()
                ),
                Check::Run(Grant::Rule(Source::CliArg))
            );
        }
    }

    #[test]
    #[cfg(windows)]
    fn bash_outside_links_and_interactive_calls_ask() {
        // MEASURED/outside-links.md (junction-cat) and
        // fixtures/authorization/grant-outside-and-repeat-120x40.json.
        let mut policy = Policy::default();
        policy.allow(Rule::parse("Bash(cat *)").unwrap(), Source::Local);
        let file = PathBuf::from(r"D:\p\note.txt");
        let mut memory = Memory {
            files: HashMap::from([(file.clone(), b"outside".to_vec())]),
            folders: places().working,
            links: vec![(file, PathBuf::from(r"D:\q\other.txt"))],
            ..Memory::default()
        };
        let mut actions = Actions::new(policy, places(), &mut memory);
        let bash = call("t1", "Bash", r#"{"command":"cat ../note.txt"}"#);
        assert!(matches!(actions.check(&bash), Check::Ask(Question {
            ask: Ask::ShellOutside { shown, .. }, ..
        }) if shown == r"D:\q\other.txt"));
        actions.effects.links.clear();
        assert!(matches!(
            actions.check(&bash),
            Check::Ask(Question {
                ask: Ask::ShellOutside { .. },
                ..
            })
        ));
        assert!(matches!(
            actions.interactive().check(&bash),
            Check::Ask(Question {
                ask: Ask::ShellOutside { .. },
                ..
            })
        ));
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
    /// streamed (differential, evidence aba0b5a6-2fb3-4334-aa0b-e947ca7ce4c7: zx1, rx7, g2,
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
    #[cfg(windows)]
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
                    answer.clone()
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

    /// An Edit of a file the Session never read runs, its result without the note that the
    /// file's state is current; an Edit of a file read since carries it
    /// (fixtures/authorization/edit-write-remaining-print.json, write-over-and-edit-failures-print.json).
    #[test]
    #[cfg(windows)]
    fn an_edit_needs_no_read_first_and_notes_a_file_read_since() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\a.txt");
        memory.files.insert(file.clone(), "alpha\n".into());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let edit = |id: &str, old: &str, new: &str| {
            let input = format!(
                r#"{{"file_path": "D:\\p\\ws\\a.txt", "old_string": "{old}", "new_string": "{new}"}}"#
            );
            call(id, "Edit", &input)
        };
        let (result, report) = actions.run(
            &edit("t1", "alpha", "beta"),
            Grant::Mode,
            &Cancel::default(),
        );
        assert_eq!(
            result.content,
            r"The file D:\p\ws\a.txt has been updated successfully."
        );
        let change = Change {
            path: file.clone(),
            before: Some(b"alpha\n".to_vec()),
            after: b"beta\n".to_vec(),
            cell: None,
        };
        assert!(matches!(report, Report::Ran { change: Some(made), .. } if made == change));
        let read = call("t2", "Read", r#"{"file_path": "D:\\p\\ws\\a.txt"}"#);
        let (result, _) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(result.content, "1\tbeta\n2\t");
        let (result, _) = actions.run(
            &edit("t3", "beta", "gamma"),
            Grant::Mode,
            &Cancel::default(),
        );
        assert_eq!(
            result.content,
            r"The file D:\p\ws\a.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        assert_eq!(memory.files[&file], b"gamma\n");
    }

    /// An Edit matches in the file's text with every CRLF read as LF, as Read shows it, and
    /// saves CRLF line ends where they outnumber bare LF ones; a Write saves its content as sent
    /// (static reading of the comparator's bundle, chunk-apeq4vjx.js `savesTextAsSent`,
    /// chunk-z95m62s3.js `lineEndings`, chunk-h8q3eefp.js `!=="CRLF"`; not measured).
    #[test]
    #[cfg(windows)]
    fn an_edit_keeps_a_files_line_ends_and_a_write_saves_as_sent() {
        let mut memory = Memory::default();
        let at = |name: &str| PathBuf::from(format!(r"D:\p\ws\{name}"));
        for (name, bytes) in [
            ("crlf.txt", "one\r\ntwo\r\nthree\r\n"),
            ("lf.txt", "one\ntwo\nthree\n"),
            ("mostly-lf.txt", "one\ntwo\r\nthree\nfour\n"),
            ("blank.txt", "\r\n\r\n"),
            ("over.txt", "old\r\ntext\r\n"),
        ] {
            memory.files.insert(at(name), bytes.into());
        }
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let edit = |name: &str, old: &str, new: &str| {
            let input = serde_json::json!({
                "file_path": at(name), "old_string": old, "new_string": new
            });
            call(name, "Edit", &input.to_string())
        };
        let read = call("r", "Read", r#"{"file_path": "D:\\p\\ws\\crlf.txt"}"#);
        let (result, _) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(result.content, "1\tone\n2\ttwo\n3\tthree\n4\t");
        let crlf = edit("crlf.txt", "one\ntwo\n", "1\n2\r\nmore\n");
        let (result, _) = actions.run(&crlf, Grant::Mode, &Cancel::default());
        assert_eq!(
            result.content,
            r"The file D:\p\ws\crlf.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        let recorded = Change::recorded(
            &crlf,
            at("crlf.txt"),
            Some(b"one\r\ntwo\r\nthree\r\n".to_vec()),
        );
        assert_eq!(
            recorded.map(|change| change.after),
            Some(b"1\r\n2\r\nmore\r\nthree\r\n".to_vec())
        );
        for (name, old, new) in [
            ("lf.txt", "one\ntwo\n", "1\n2\n"),
            ("mostly-lf.txt", "two\nthree\n", "2\n3\r\n"),
            ("blank.txt", "", "a\nb\n"),
            ("made.txt", "", "a\nb\n"),
        ] {
            let (result, _) = actions.run(&edit(name, old, new), Grant::Mode, &Cancel::default());
            assert!(result.content.contains("has been updated"), "{name}");
        }
        let read = call("r2", "Read", r#"{"file_path": "D:\\p\\ws\\over.txt"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let input = serde_json::json!({ "file_path": at("over.txt"), "content": "new\ntext\n" });
        let write = call("w", "Write", &input.to_string());
        let (result, _) = actions.run(&write, Grant::Mode, &Cancel::default());
        assert!(result.content.contains("has been updated"), "{result:?}");
        for (name, bytes) in [
            ("crlf.txt", "1\r\n2\r\nmore\r\nthree\r\n"),
            ("lf.txt", "1\n2\nthree\n"),
            ("mostly-lf.txt", "one\n2\n3\r\nfour\n"),
            ("blank.txt", "a\r\nb\r\n"),
            ("made.txt", "a\nb\n"),
            ("over.txt", "new\ntext\n"),
        ] {
            let saved = String::from_utf8_lossy(&memory.files[&at(name)]).into_owned();
            assert_eq!(saved, bytes, "{name}");
        }
    }

    /// CRLF line ends are saved when they outnumber bare LF ones in the first 4096 UTF-16 units
    /// of the file; a tie, or a file with no line end there, saves as it stands.
    #[test]
    fn edit_text_counts_line_ends_in_the_first_4096_units() {
        assert!(EditText::of(b"a\r\nb\r\nc\n").crlf);
        assert!(!EditText::of(b"a\r\nb\n").crlf);
        assert!(!EditText::of(b"no line end").crlf);
        // 2048 bare LF fill the first 4096 units; the CRLF after them outnumber them in the
        // whole text but are not counted.
        let lf_first = format!("{}{}", "a\n".repeat(2048), "b\r\n".repeat(3000));
        assert!(!EditText::of(lf_first.as_bytes()).crlf);
        // 1365 CRLF and a one-unit character fill the first 4096 units; the bare LF after them
        // are not counted.
        let crlf_first = format!("{}\u{e9}{}", "a\r\n".repeat(1365), "b\n".repeat(2000));
        assert!(EditText::of(crlf_first.as_bytes()).crlf);
        let within = format!(
            "{}{}{}",
            "\u{e9}".repeat(4090),
            "\r\n".repeat(3),
            "\n".repeat(3)
        );
        assert!(EditText::of(within.as_bytes()).crlf);
        let past = format!("{}{}", "\u{e9}".repeat(4095), "\r\n".repeat(3));
        assert!(!EditText::of(past.as_bytes()).crlf);
        // A four-byte character is two units: after it, a CRLF whose LF is unit 4096 counts and
        // one whose LF is unit 4097 does not.
        let emoji_within = format!("{}\u{1F600}\r\n\n\n", "x".repeat(4092));
        assert!(EditText::of(emoji_within.as_bytes()).crlf);
        let emoji_past = format!("{}\u{1F600}\r\n", "x".repeat(4093));
        assert!(!EditText::of(emoji_past.as_bytes()).crlf);
        assert_eq!(EditText::of(b"a\r\nb\rc\n").text, b"a\nb\rc\n");
    }

    /// The bytes outside the replaced span change only by the file's line ends: a lone CR, also
    /// one before a CRLF, stays; a CRLF in new_string becomes one CRLF in a CRLF file.
    #[test]
    fn edit_text_keeps_the_bytes_around_the_replacement() {
        assert_eq!(
            EditText::of(b"a\r\r\nb\r\n").replaced("b", "B"),
            b"a\r\r\nB\r\n"
        );
        assert_eq!(
            EditText::of(b"a\rb\r\nc\r\n").replaced("c", "C"),
            b"a\rb\r\nC\r\n"
        );
        assert_eq!(EditText::of(b"a\rb\nc\n").replaced("c", "C"), b"a\rb\nC\n");
        let crlf = EditText::of(b"one\r\ntwo\r\n");
        assert_eq!(crlf.replaced("one\n", "1\r\n1b\n"), b"1\r\n1b\r\ntwo\r\n");
        assert_eq!(
            EditText::of(b"\r\n").saved(b"a\r\nb\n".to_vec()),
            b"a\r\nb\r\n"
        );
        let several = EditText::of(b"x\r\ny\r\nx\r\n");
        assert_eq!(several.occurrences("x\n"), 2);
        assert_eq!(
            several.replaced("x\n", "z\nz\n"),
            b"z\r\nz\r\ny\r\nz\r\nz\r\n"
        );
    }

    /// A file with no line end, or none at all, is saved as the edited text stands.
    #[test]
    fn edit_text_saves_a_file_without_line_ends_as_it_stands() {
        let line = EditText::of(b"abc");
        assert!(!line.crlf);
        assert_eq!(line.replaced("b", "\n"), b"a\nc");
        let empty = EditText::of(b"");
        assert!(!empty.crlf);
        assert_eq!(empty.occurrences("x"), 0);
        assert_eq!(empty.saved(b"a\r\nb\n".to_vec()), b"a\r\nb\n");
    }

    /// A file that starts with either UTF-16 byte-order mark keeps its bytes as they are.
    #[test]
    fn edit_text_leaves_utf16_files_byte_wise() {
        for bytes in [
            [0xFE, 0xFF, b'\r', b'\n', b'\r', b'\n'],
            [0xFF, 0xFE, b'\r', b'\n', b'\r', b'\n'],
        ] {
            let text = EditText::of(&bytes);
            assert!(!text.crlf, "{bytes:?}");
            assert_eq!(text.text, bytes, "{bytes:?}");
        }
    }

    /// A Write of a new file outside the working directories asks with its change and offers
    /// acceptEdits with the file's folder (fixtures/authorization/edit-write-remaining-120x40.json,
    /// its outside Write); taking it switches the mode and adds the folder, which the next
    /// request announces.
    #[test]
    #[cfg(windows)]
    fn a_write_outside_offers_accept_edits_with_its_folder() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\outside\\new.txt", "content": "outside note\n"}"#,
        );
        let Check::Ask(question) = actions.check(&write) else {
            panic!("a Write asks in the default mode")
        };
        let folder = PathBuf::from(r"D:\p\outside");
        assert_eq!(question.offer, Offer::AcceptEditsIn(folder.clone()));
        let change = Change {
            path: PathBuf::from(r"D:\p\outside\new.txt"),
            before: None,
            after: b"outside note\n".to_vec(),
            cell: None,
        };
        assert_eq!(question.change, Some(change));
        assert_eq!(
            actions.judged().accept(&question.offer),
            (Grant::Mode, Some(folder.clone()))
        );
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        assert_eq!(
            actions.places().holding(&folder.join("new.txt")),
            Some(folder.as_path())
        );
    }

    /// In acceptEdits, a Write outside the working directories offers its folder alone, which
    /// adds it and leaves the mode (fixtures/settings/add-dir-120x40-and-print.json,
    /// writeOutsideAddedDir).
    #[test]
    #[cfg(windows)]
    fn a_write_outside_in_accept_edits_offers_its_folder_alone() {
        let mut memory = Memory::default();
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\extraB\\note.txt", "content": "c09 note\n"}"#,
        );
        let Check::Ask(question) = actions.check(&write) else {
            panic!("a Write outside asks in acceptEdits")
        };
        let folder = PathBuf::from(r"D:\p\extraB");
        assert_eq!(question.offer, Offer::SessionFolder(folder.clone()));
        assert_eq!(
            actions.judged().accept(&question.offer),
            (Grant::Rule(Source::Session), Some(folder.clone()))
        );
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        assert!(actions.places().holding(&folder.join("note.txt")).is_some());
    }

    /// A Write's or an Edit's deny rules come before its file is read, after only the check that
    /// an Edit changes something: an Edit rule refuses an Edit whatever its old_string would find,
    /// and a Read rule refuses a change to a file the Session may not read, in every mode, each
    /// listed among the denials; nothing is written (evidence
    /// 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4, cases deny-default and deny-bypass).
    #[test]
    #[cfg(windows)]
    fn deny_rules_refuse_a_change_before_its_file_is_read() {
        let mut memory = Memory::default();
        let a = PathBuf::from(r"D:\p\ws\src\a.txt");
        let secret = PathBuf::from(r"D:\p\ws\secret\data.txt");
        memory.files.insert(a.clone(), b"alpha\nalpha\n".to_vec());
        memory
            .files
            .insert(secret.clone(), b"secret line\n".to_vec());
        let launch = Launch {
            mode: Some(Mode::BypassPermissions),
            deny: vec![
                Rule::parse("Edit(src/a.txt)").unwrap(),
                Rule::parse("Read(secret/**)").unwrap(),
            ],
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let edit = |file: &str, old: &str, new: &str| {
            let input = format!(
                r#"{{"file_path": "D:\\p\\ws\\{file}", "old_string": "{old}", "new_string": "{new}"}}"#
            );
            call("t1", "Edit", &input)
        };
        let write = |file: &str| {
            let input = format!(r#"{{"file_path": "D:\\p\\ws\\{file}", "content": "x\n"}}"#);
            call("t1", "Write", &input)
        };
        let refusal = |actions: &mut Actions<_>, call: &ToolUse| match actions.check(call) {
            Check::Refuse(result, report) => (result.content, report),
            other => panic!("{} is refused: {other:?}", call.input["file_path"]),
        };
        let path_denied = "<tool_use_error>File is in a directory that is denied by your \
                           permission settings.</tool_use_error>";
        for old in ["zeta", "alpha", r"alpha\nalpha"] {
            assert_eq!(
                refusal(&mut actions, &edit(r"src\\a.txt", old, "beta")),
                (path_denied.to_owned(), Report::Denied),
                "{old:?}"
            );
        }
        assert_eq!(
            refusal(&mut actions, &edit(r"src\\a.txt", "alpha", "alpha")),
            (
                format!("<tool_use_error>{NO_CHANGE}</tool_use_error>"),
                Report::Refused
            )
        );
        let read_denied = |verb: &str| {
            format!(
                "<tool_use_error>File is covered by a Read deny rule in your permission settings \
                 and cannot be {verb}.</tool_use_error>"
            )
        };
        for old in ["secret line", "absent"] {
            assert_eq!(
                refusal(&mut actions, &edit(r"secret\\data.txt", old, "x")),
                (read_denied("edited"), Report::Denied),
                "{old:?}"
            );
        }
        for file in [r"secret\\data.txt", r"secret\\new.txt"] {
            assert_eq!(
                refusal(&mut actions, &write(file)),
                (read_denied("written"), Report::Denied),
                "{file}"
            );
        }
        assert_eq!(memory.files[&a], b"alpha\nalpha\n");
        assert_eq!(memory.files[&secret], b"secret line\n");
        assert_eq!(memory.files.len(), 2);
    }

    /// The extension and trailing dots and spaces are read in chunk-apeq4vjx.js
    /// (mayWriteWithoutFullRead) and chunk-2mqctdsf.js (yP), not measured.
    #[test]
    #[cfg(windows)]
    fn write_requires_a_read_only_for_an_existing_notebook_in_the_workspace() {
        for name in ["nb.ipynb", "upper.IPYNB", "mixed.IpYnB. . "] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let write = call(
                "w",
                "Write",
                &format!(r#"{{"file_path":"{name}","content":"new"}}"#),
            );
            assert!(matches!(actions.check(&write), Check::Ask(_)));
            let path = Path::new(r"D:\p\ws").join(name);
            actions.effects.write(&path, b"original").unwrap();
            let error =
                ToolResult::not_run("w", format!("<tool_use_error>{NOT_READ}</tool_use_error>"));
            assert_eq!(
                actions.run(&write, Grant::Mode, &Cancel::default()),
                (error.clone(), Report::Refused)
            );
            assert_eq!(actions.check(&write), Check::Refuse(error, Report::Refused));
            assert_eq!(memory.files[&path], b"original");
        }
    }

    /// Ordering and the repeated check at execution are read in chunk-pxyy77ek.js and
    /// chunk-apeq4vjx.js, not measured. The notebook error is measured in
    /// fixtures/authorization/notebook-edit-write-tools-print.json.
    #[test]
    #[cfg(windows)]
    fn edit_notebook_checks_creation_before_the_suffix_and_the_suffix_before_read_access() {
        let mut memory = Memory::default();
        let path = PathBuf::from(r"D:\p\ws\nb.ipynb");
        memory.files.insert(path.clone(), b"alpha".to_vec());
        let rules = SourceSettings {
            ask: vec![Rule::parse("Read(nb.ipynb)").unwrap()],
            ..SourceSettings::default()
        };
        let policy = Policy::new(&Launch::default(), &[(Source::User, &rules)], true);
        let mut actions = Actions::new(policy, places(), &mut memory);
        let edit = |file: &str, old: &str| {
            call(
                "e",
                "Edit",
                &format!(r#"{{"file_path":"{file}","old_string":"{old}","new_string":"beta"}}"#),
            )
        };
        let error = |text: &str| {
            ToolResult::not_run("e", format!("<tool_use_error>{text}</tool_use_error>"))
        };
        assert_eq!(
            actions.check(&edit("missing.ipynb", "alpha")),
            Check::Refuse(
                error(r"File does not exist. Note: your current working directory is D:\p\ws."),
                Report::Refused
            )
        );
        assert_eq!(
            actions.check(&edit("nb.ipynb", "")),
            Check::Refuse(
                error("Cannot create new file - file already exists."),
                Report::Refused
            )
        );
        let call = edit("nb.ipynb", "alpha");
        let result = error("File is a Jupyter Notebook. Use the NotebookEdit to edit this file.");
        assert_eq!(
            actions.check(&call),
            Check::Refuse(result.clone(), Report::Refused)
        );
        assert_eq!(
            actions.run(&call, Grant::Mode, &Cancel::default()),
            (result, Report::Refused)
        );
        assert_eq!(memory.files[&path], b"alpha");
    }

    /// An Edit of a file that does not exist is refused before the permission check with the Read
    /// tool's text, unless its old_string is empty, which makes the file and says it updated it,
    /// its state current; an empty old_string over a file that holds more than whitespace is
    /// refused (evidence 1fc9bdc6-16e6-4afd-8bdd-a50e6742b6a4, cases create-default and
    /// create-acceptedits).
    #[test]
    #[cfg(windows)]
    fn an_edit_of_a_missing_file_fails_unless_it_makes_the_file() {
        let mut memory = Memory::default();
        let full = PathBuf::from(r"D:\p\ws\b.txt");
        let blank = PathBuf::from(r"D:\p\ws\blank.txt");
        memory.files.insert(full.clone(), b"beta line\n".to_vec());
        memory.files.insert(blank.clone(), b"  \n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let edit = |file: &str, old: &str, new: &str| {
            let input = format!(
                r#"{{"file_path": "D:\\p\\ws\\{file}", "old_string": "{old}", "new_string": "{new}"}}"#
            );
            call("t1", "Edit", &input)
        };
        let refused = |text: &str| {
            Check::Refuse(
                ToolResult::not_run("t1", format!("<tool_use_error>{text}</tool_use_error>")),
                Report::Refused,
            )
        };
        assert_eq!(
            actions.check(&edit("missing.txt", "x", "y")),
            refused(r"File does not exist. Note: your current working directory is D:\p\ws.")
        );
        assert_eq!(
            actions.check(&edit("b.txt", "", "z")),
            refused("Cannot create new file - file already exists.")
        );
        let Check::Ask(question) = actions.check(&edit("made.txt", "", "made\\n")) else {
            panic!("an Edit that makes a file asks in the default mode")
        };
        let made = PathBuf::from(r"D:\p\ws\made.txt");
        assert_eq!(
            question.change,
            Some(Change {
                path: made.clone(),
                before: None,
                after: b"made\n".to_vec(),
                cell: None,
            })
        );
        let (result, _) = actions.run(
            &edit("made.txt", "", "made\\n"),
            Grant::Rule(Source::Session),
            &Cancel::default(),
        );
        assert_eq!(
            result.content,
            r"The file D:\p\ws\made.txt has been updated successfully. (file state is current in your context — no need to Read it back)"
        );
        let Check::Ask(question) = actions.check(&edit("blank.txt", "", "filled\\n")) else {
            panic!("an Edit of a blank file asks in the default mode")
        };
        assert_eq!(
            question.change.map(|change| change.after),
            Some(b"filled\n".to_vec())
        );
        assert_eq!(memory.files[&made], b"made\n");
        assert_eq!(memory.files[&full], b"beta line\n");
    }

    /// The Session reads a file before someone else rewrites it (measured on 2026-12-14,
    /// cases changed-write, changed-edit-gone and changed-edit).
    #[cfg(windows)]
    fn changed_since_read<'a>(memory: &'a mut Memory, now: &[u8]) -> Actions<&'a mut Memory> {
        let file = PathBuf::from(r"D:\p\ws\read.txt");
        memory.files.insert(file.clone(), b"read line\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), memory);
        let read = call("t1", "Read", r#"{"file_path": "D:\\p\\ws\\read.txt"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        actions.effects.write(&file, now).unwrap();
        actions
    }

    #[cfg(windows)]
    fn edit_read_line() -> ToolUse {
        call(
            "t2",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "old_string": "read line", "new_string": "new line"}"#,
        )
    }

    #[cfg(windows)]
    fn modified_refusal() -> Check {
        Check::Refuse(
            ToolResult::not_run(
                "t2",
                "<tool_use_error>File has been modified since read, either by the user or by a \
                 linter. Read it again before attempting to write it.</tool_use_error>",
            ),
            Report::Refused,
        )
    }

    /// Measured on 2026-12-14, case changed-write.
    #[test]
    #[cfg(windows)]
    fn changed_since_read_refuses_a_write_before_asking() {
        let mut memory = Memory::default();
        let now = b"read line\nadded meanwhile\n";
        let mut actions = changed_since_read(&mut memory, now);
        let write = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "content": "new line\n"}"#,
        );
        assert_eq!(actions.check(&write), modified_refusal());
        assert_eq!(memory.files[Path::new(r"D:\p\ws\read.txt")], now);
    }

    /// Measured on 2026-12-14, case changed-edit-gone.
    #[test]
    #[cfg(windows)]
    fn changed_since_read_takes_precedence_over_a_missing_string() {
        let mut memory = Memory::default();
        let now = b"another line\n";
        let mut actions = changed_since_read(&mut memory, now);
        let edit = edit_read_line();
        assert_eq!(actions.check(&edit), modified_refusal());
        assert_eq!(memory.files[Path::new(r"D:\p\ws\read.txt")], now);
    }

    /// Measured on 2026-12-14, case changed-edit.
    #[test]
    #[cfg(windows)]
    fn changed_since_read_previews_and_edits_the_current_file_with_a_note() {
        let mut memory = Memory::default();
        let now = b"read line\nadded meanwhile\n";
        let mut actions = changed_since_read(&mut memory, now);
        let edit = edit_read_line();
        let Check::Ask(question) = actions.check(&edit) else {
            panic!("an Edit that still applies asks in the default mode")
        };
        let file = PathBuf::from(r"D:\p\ws\read.txt");
        let after = b"new line\nadded meanwhile\n";
        assert_eq!(
            question.change,
            Some(Change {
                path: file.clone(),
                before: Some(now.to_vec()),
                after: after.to_vec(),
                cell: None,
            })
        );
        let (result, _) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(
            result.content,
            format!(r"The file D:\p\ws\read.txt has been updated successfully.{MODIFIED}")
        );
        assert_eq!(memory.files[&file], after);
    }

    /// Only replace_all can recover an ambiguous Edit. The saved file becomes the next
    /// comparison's baseline (static reading of the comparator's bundle, chunk-apeq4vjx.js).
    #[test]
    #[cfg(windows)]
    fn changed_since_read_requires_replace_all_for_multiple_matches() {
        let mut memory = Memory::default();
        let mut actions = changed_since_read(&mut memory, b"read line\nread line\n");
        let mut edit = edit_read_line();
        assert_eq!(actions.check(&edit), modified_refusal());
        edit.input.insert("replace_all".into(), Value::Bool(true));
        assert!(matches!(actions.check(&edit), Check::Ask(_)));
        let (result, _) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert!(result.content.ends_with(MODIFIED));
        let file = Path::new(r"D:\p\ws\read.txt");
        assert_eq!(actions.effects.files[file], b"new line\nnew line\n");
        let write = call(
            "t3",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "content": "last line\n"}"#,
        );
        assert!(matches!(actions.check(&write), Check::Ask(_)));
        actions.run(&write, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(actions.effects.files[file], b"last line\n");
        assert!(matches!(actions.check(&write), Check::Ask(_)));
    }

    /// A second Read replaces the first one, even under another spelling of the path (static
    /// reading of the comparator's bundle, chunk-951pchen.js and chunk-apeq4vjx.js).
    #[test]
    #[cfg(windows)]
    fn changed_since_read_is_cleared_by_reading_again() {
        let mut memory = Memory::default();
        let mut actions = changed_since_read(&mut memory, b"another line\n");
        let read = call("t3", "Read", r#"{"file_path": "D:\\P\\WS\\READ.TXT"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let write = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "content": "new line\n"}"#,
        );
        assert!(matches!(actions.check(&write), Check::Ask(_)));
        let file = Path::new(r"D:\p\ws\read.txt");
        actions.effects.write(file, b"read line\n").unwrap();
        assert_eq!(actions.check(&write), modified_refusal());
        actions.clear_session();
        assert!(matches!(actions.check(&write), Check::Ask(_)));
    }

    /// A recovered Edit records the new file but cannot vouch for the Model's context until
    /// another Read (static reading of the comparator's bundle, chunk-apeq4vjx.js).
    #[test]
    #[cfg(windows)]
    fn changed_since_read_recovery_does_not_make_the_context_current() {
        let mut memory = Memory::default();
        let mut actions = changed_since_read(&mut memory, b"read line\nadded meanwhile\n");
        let edit = edit_read_line();
        let undo = call(
            "t3",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "old_string": "new line", "new_string": "read line"}"#,
        );
        let grant = Grant::Rule(Source::Session);
        let cancel = Cancel::default();
        let (first, _) = actions.run(&edit, grant, &cancel);
        assert!(first.content.ends_with(MODIFIED));
        let (second, _) = actions.run(&undo, grant, &cancel);
        assert_eq!(
            second.content,
            r"The file D:\p\ws\read.txt has been updated successfully."
        );
        let read = call("t4", "Read", r#"{"file_path": "D:\\p\\ws\\read.txt"}"#);
        actions.run(&read, Grant::Workspace, &cancel);
        let (third, _) = actions.run(&edit, grant, &cancel);
        assert!(third.content.ends_with(CURRENT));
    }

    /// A range Read can detect changes outside the range but does not put the rest of the
    /// file in context (static reading of the comparator's bundle, chunk-951pchen.js).
    #[test]
    #[cfg(windows)]
    fn changed_since_read_detects_changes_outside_a_read_range() {
        let mut memory = Memory::default();
        let mut actions = changed_since_read(&mut memory, b"read line\nanother line\n");
        let read = call(
            "t3",
            "Read",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "limit": 1}"#,
        );
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let edit = edit_read_line();
        let (result, _) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(
            result.content,
            r"The file D:\p\ws\read.txt has been updated successfully."
        );
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let file = Path::new(r"D:\p\ws\read.txt");
        actions.effects.write(file, b"new line\nchanged\n").unwrap();
        let write = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "content": "x"}"#,
        );
        assert_eq!(actions.check(&write), modified_refusal());
    }

    /// An Edit whose file changed while its prompt was open so that it holds old_string twice
    /// writes nothing: a file the Session never read fails with the input check's text, not as a
    /// tool_use_error (evidence d9f504d6-edd5-4b44-b7e2-e21ae4159e55, case stale-edit-many), and
    /// one it read with the stale text (static reading of the comparator's bundle).
    #[test]
    #[cfg(windows)]
    fn a_changed_file_holding_old_string_twice_is_not_edited() {
        let mut memory = Memory::default();
        let file = PathBuf::from(r"D:\p\ws\unread.txt");
        memory.files.insert(file.clone(), b"unread line\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let edit = call(
            "t1",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\unread.txt", "old_string": "unread line", "new_string": "edited line"}"#,
        );
        assert!(matches!(actions.check(&edit), Check::Ask(_)));
        let twice = b"unread line\nunread line\n".to_vec();
        actions.effects.files.insert(file.clone(), twice.clone());
        let (result, report) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(report, Report::Refused);
        assert_eq!(result.outcome, Outcome::NotRun);
        assert_eq!(result.content, many_matches(2, "unread line"));
        let read_file = PathBuf::from(r"D:\p\ws\read.txt");
        actions
            .effects
            .files
            .insert(read_file.clone(), b"one\n".to_vec());
        let read = call("t2", "Read", r#"{"file_path": "D:\\p\\ws\\read.txt"}"#);
        actions.run(&read, Grant::Workspace, &Cancel::default());
        let edit = call(
            "t3",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\read.txt", "old_string": "one", "new_string": "two"}"#,
        );
        assert!(matches!(actions.check(&edit), Check::Ask(_)));
        actions
            .effects
            .files
            .insert(read_file.clone(), b"one\none\n".to_vec());
        let (result, _) = actions.run(&edit, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(result.content, STALE);
        assert_eq!(memory.files[&file], twice);
        assert_eq!(memory.files[&read_file], b"one\none\n");
    }

    /// A Write or an Edit of an existing file the Session never read is judged by its Read
    /// permission: where the Session may read the file without asking, the file is changed unread
    /// (fixtures/authorization/write-over-and-edit-failures-print.json, unread.txt in
    /// acceptEdits); where it may not, the call is refused before the permission check
    /// (fixtures/settings/add-dir-120x40-and-print.json, print-accept-edits-not-added, its Edit;
    /// the Write and the Edit outside in the default mode and acceptEdits, and under a Read ask
    /// rule, measured outside any fixture: evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, cases
    /// outside-* and askrule-acceptEdits).
    #[test]
    #[cfg(windows)]
    fn an_unread_file_is_changed_only_where_it_may_be_read_without_asking() {
        let mut memory = Memory::default();
        let unread = PathBuf::from(r"D:\p\ws\unread.txt");
        let outside = PathBuf::from(r"D:\p\extraA\a.txt");
        memory
            .files
            .insert(unread.clone(), b"unread original\n".to_vec());
        memory.files.insert(outside.clone(), b"alpha\n".to_vec());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let not_read = Check::Refuse(
            ToolResult::not_run("t1", format!("<tool_use_error>{NOT_READ}</tool_use_error>")),
            Report::Refused,
        );
        let outside_edit = call(
            "t1",
            "Edit",
            r#"{"file_path": "D:\\p\\extraA\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        );
        assert_eq!(actions.check(&outside_edit), not_read);
        let outside_write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\extraA\\a.txt", "content": "beta\n"}"#,
        );
        assert_eq!(actions.check(&outside_write), not_read);
        let inside = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\unread.txt", "content": "unread replaced\n"}"#,
        );
        assert_eq!(actions.check(&inside), Check::Run(Grant::Mode));
        let (result, _) = actions.run(&inside, Grant::Mode, &Cancel::default());
        assert_eq!(
            result,
            ToolResult::ran(
                "t2",
                r"The file D:\p\ws\unread.txt has been updated successfully. (file state is current in your context — no need to Read it back)",
                None
            )
        );
        assert_eq!(memory.files[&unread], b"unread replaced\n");
        assert_eq!(memory.files[&outside], b"alpha\n");
    }

    /// A file made while a Write's Create prompt was open, which the Session never read, is
    /// written over, the change being the diff against what the file held then (evidence
    /// d9f504d6-edd5-4b44-b7e2-e21ae4159e55 and 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc, case
    /// stale-write-new), where the Session may read it
    /// without asking; outside the working directories the Write is refused instead (static
    /// reading of the comparator's bundle, chunk-apeq4vjx.js).
    #[test]
    #[cfg(windows)]
    fn a_file_made_while_its_create_prompt_was_open_is_written_over() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\fresh.txt", "content": "new line\n"}"#,
        );
        let Check::Ask(question) = actions.check(&write) else {
            panic!("a Write asks in the default mode")
        };
        assert_eq!(question.change.and_then(|change| change.before), None);
        let fresh = PathBuf::from(r"D:\p\ws\fresh.txt");
        actions
            .effects
            .files
            .insert(fresh.clone(), b"made meanwhile\n".to_vec());
        let (result, report) =
            actions.run(&write, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(
            result,
            ToolResult::ran(
                "t1",
                r"The file D:\p\ws\fresh.txt has been updated successfully. (file state is current in your context — no need to Read it back)",
                None
            )
        );
        let change = Change {
            path: fresh.clone(),
            before: Some(b"made meanwhile\n".to_vec()),
            after: b"new line\n".to_vec(),
            cell: None,
        };
        assert!(matches!(report, Report::Ran { change: Some(made), .. } if made == change));

        let outside = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\outside\\new.txt", "content": "outside note\n"}"#,
        );
        assert!(matches!(actions.check(&outside), Check::Ask(_)));
        let made = PathBuf::from(r"D:\p\outside\new.txt");
        actions
            .effects
            .files
            .insert(made.clone(), b"made meanwhile\n".to_vec());
        let (result, report) =
            actions.run(&outside, Grant::Rule(Source::Session), &Cancel::default());
        assert_eq!(
            result,
            ToolResult::not_run("t2", format!("<tool_use_error>{NOT_READ}</tool_use_error>"))
        );
        assert_eq!(report, Report::Refused);
        assert_eq!(memory.files[&fresh], b"new line\n");
        assert_eq!(memory.files[&made], b"made meanwhile\n");
    }

    /// An Edit of a file the Session has not read, or a Write over one, where a Read of the file
    /// would itself need approval, is refused as unread before the permission check and is not a
    /// denial (fixtures/settings/add-dir-120x40-and-print.json, print-accept-edits-not-added). A
    /// deny rule still refuses first, as the comparator checks it before the read; a new file, a
    /// file a Read reaches and a file the Session read go on to the permission check.
    #[test]
    #[cfg(windows)]
    fn a_change_to_an_unread_file_a_read_cannot_reach_waits_for_a_read() {
        let mut memory = Memory::default();
        memory
            .files
            .insert(PathBuf::from(r"D:\p\extraA\a.txt"), "alpha\n".into());
        memory
            .files
            .insert(PathBuf::from(r"D:\p\ws\b.txt"), "beta\n".into());
        let launch = Launch {
            mode: Some(Mode::AcceptEdits),
            ..Launch::default()
        };
        let mut actions = Actions::new(Policy::new(&launch, &[], true), places(), &mut memory);
        let read_first = |id: &str| {
            Check::Refuse(
                ToolResult::not_run(
                    id,
                    "<tool_use_error>File has not been read yet. Read it first before writing \
                     to it.</tool_use_error>",
                ),
                Report::Refused,
            )
        };
        let edit = call(
            "t1",
            "Edit",
            r#"{"file_path": "D:\\p\\extraA\\a.txt", "old_string": "alpha", "new_string": "beta"}"#,
        );
        assert_eq!(actions.check(&edit), read_first("t1"));
        let write = call(
            "t2",
            "Write",
            r#"{"file_path": "D:\\p\\extraA\\a.txt", "content": "x"}"#,
        );
        assert_eq!(actions.check(&write), read_first("t2"));
        let new = call(
            "t3",
            "Write",
            r#"{"file_path": "D:\\p\\extraA\\new.txt", "content": "x"}"#,
        );
        assert!(matches!(actions.check(&new), Check::Ask(_)));
        let inside = call(
            "t4",
            "Edit",
            r#"{"file_path": "D:\\p\\ws\\b.txt", "old_string": "beta", "new_string": "gamma"}"#,
        );
        assert_eq!(actions.check(&inside), Check::Run(Grant::Mode));
        actions.read.push(PathBuf::from(r"D:\p\extraA\a.txt"));
        assert!(matches!(actions.check(&edit), Check::Ask(_)));

        let mut memory = Memory::default();
        memory
            .files
            .insert(PathBuf::from(r"D:\p\extraA\a.txt"), "alpha\n".into());
        let source = SourceSettings {
            deny: vec![Rule::parse("Edit(//d/p/extraA/**)").unwrap()],
            ..SourceSettings::default()
        };
        let policy = Policy::new(&launch, &[(Source::User, &source)], true);
        let mut actions = Actions::new(policy, places(), &mut memory);
        assert_eq!(
            actions.check(&edit),
            Check::Refuse(
                ToolResult::not_run(
                    "t1",
                    "<tool_use_error>File is in a directory that is denied by your permission \
                     settings.</tool_use_error>",
                ),
                Report::Denied,
            )
        );
    }

    /// A Write of a new file says it created it; a Write over a file that was read says it updated
    /// it, as the comparator's does
    /// (fixtures/authorization/write-default-and-accept-edits-print.json;
    /// write-over-and-edit-failures-print.json, existing.txt).
    #[test]
    #[cfg(windows)]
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
    #[cfg(windows)]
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
    /// ping's leading CRLF goes (differential evidence 61488211-c61f-4abc-af5f-506be06e21b6,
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
    #[cfg(windows)]
    fn choice_two_for_a_path_adds_a_working_directory_and_announces_it() {
        let mut memory = Memory::default();
        let marker = PathBuf::from(r"D:\p\ws\marker");
        let mkdir = call("t1", "Bash", r#"{"command": "mkdir -p marker"}"#);
        {
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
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
        let shared = actions.judgement();
        let mut sent = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Again.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, q| {
                let (grant, dir) = judged(&shared).accept(&q.offer);
                Answer::Granted(grant, dir)
            },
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
        assert_eq!(actions.places().working.len(), 2);
        assert_eq!(
            actions.judged().accept(&Offer::Directory(marker)),
            (Grant::Rule(Source::Session), None)
        );

        // A Git Bash path in an added folder is in a working directory too, so its choice 2
        // offers the folder that holds it (differential evidence
        // 2adb76b0-bfb7-4a88-8dd0-b9692f18c668, ad-session-w).
        let mut memory = Memory::default();
        let mut places = places();
        places.add(PathBuf::from(r"D:\p\extraA"));
        memory.folders.push(PathBuf::from(r"D:\p\extraA"));
        let mut actions = Actions::new(Policy::default(), places, &mut memory);
        let mkdir = call("t2", "Bash", r#"{"command": "mkdir /d/p/extraA/c09-sub"}"#);
        let Check::Ask(question) = actions.check(&mkdir) else {
            panic!("mkdir needs approval")
        };
        assert_eq!(
            question.offer,
            Offer::Directory(PathBuf::from(r"D:\p\extraA"))
        );
    }

    /// fixtures/authorization/grant-update-request-120x40.json (ADR 0048): choice 2 for the
    /// primary working directory itself is still announced, once, without adding it twice;
    /// grant-outside-and-repeat-120x40.json: a folder `--add-dir` added is not announced.
    #[test]
    fn granting_the_primary_folder_announces_it_once() {
        let mut memory = Memory::default();
        let root = PathBuf::from(r"D:\p\ws");
        let actions = Actions::new(Policy::default(), places(), &mut memory);
        assert_eq!(
            actions.judged().accept(&Offer::Directory(root.clone())),
            (Grant::Rule(Source::Session), Some(root.clone()))
        );
        assert_eq!(
            actions.judged().accept(&Offer::Directory(root.clone())),
            (Grant::Rule(Source::Session), None)
        );
        assert_eq!(actions.places().working, std::slice::from_ref(&root));
        let added = PathBuf::from(r"D:\p\extra");
        let places = Places {
            working: vec![root, added.clone()],
            home: None,
        };
        let actions = Actions::new(Policy::default(), places, &mut memory);
        assert_eq!(
            actions.judged().accept(&Offer::Directory(added)),
            (Grant::Rule(Source::Session), None)
        );
    }

    /// Runs a Turn whose one reply holds `command` as a Bash call answered with choice 2, and
    /// returns the request after the call's result.
    fn granted(actions: &mut Actions<&mut Memory>, command: &str) -> Vec<Message> {
        let shared = actions.judgement();
        let bash = call(
            "t1",
            "Bash",
            &serde_json::json!({ "command": command }).to_string(),
        );
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(vec![Content::ToolUse(bash)], "tool_use"),
        ];
        let mut sent = Vec::new();
        run_turn(
            actions,
            &[Message::User("Go.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, q| {
                let (grant, dir) = judged(&shared).accept(&q.offer);
                Answer::Granted(grant, dir)
            },
            &mut |_| {},
            &Cancel::default(),
            &mut |_| Ok(()),
        )
        .unwrap();
        sent.pop().unwrap()
    }

    /// fixtures/authorization/grant-outside-and-repeat-120x40.json: choice 2 for a target outside
    /// the working directories offers its folder, its parent while it does not exist, and adds that
    /// folder, announced in the next request (w10-e2-outside's first prompt). A folder inside one
    /// added before is offered and announced in its turn (its second prompt); a folder already in
    /// the list is not announced again (w10-e2-twice).
    #[test]
    #[cfg(windows)]
    fn choice_two_for_a_path_outside_grants_its_folder() {
        let update = |dir: &str| {
            Message::System(format!(
                "# Environment update\n - Additional working directories added:\n  - {dir}"
            ))
        };
        let offer = |actions: &mut Actions<&mut Memory>, command: &str| {
            let bash = call(
                "t1",
                "Bash",
                &serde_json::json!({ "command": command }).to_string(),
            );
            match actions.check(&bash) {
                Check::Ask(question) => question.offer,
                check => panic!("{command} needs approval: {check:?}"),
            }
        };
        // w10-e2-outside: x does not exist, then it does.
        let mut memory = Memory::default();
        memory.folders.push(PathBuf::from(r"D:\p"));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert_eq!(
            offer(&mut actions, "mkdir -p ../x"),
            Offer::Directory(PathBuf::from(r"D:\p"))
        );
        assert_eq!(
            granted(&mut actions, "mkdir -p ../x").last(),
            Some(&update(r"D:\p"))
        );
        drop(actions);
        memory.folders.push(PathBuf::from(r"D:\p\x"));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.judged().places.add(PathBuf::from(r"D:\p"));
        assert_eq!(
            offer(&mut actions, "mkdir -p ../x"),
            Offer::Directory(PathBuf::from(r"D:\p\x"))
        );
        assert_eq!(
            granted(&mut actions, "mkdir -p ../x").last(),
            Some(&update(r"D:\p\x"))
        );
        // w10-e2-twice: x exists before; the second grant of x sends no update.
        let mut memory = Memory::default();
        memory.folders.push(PathBuf::from(r"D:\p\x"));
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert_eq!(
            offer(&mut actions, "mkdir -p ../x/y"),
            Offer::Directory(PathBuf::from(r"D:\p\x"))
        );
        assert_eq!(
            granted(&mut actions, "mkdir -p ../x/y").last(),
            Some(&update(r"D:\p\x"))
        );
        assert_eq!(
            offer(&mut actions, "mkdir -p ../x/z"),
            Offer::Directory(PathBuf::from(r"D:\p\x"))
        );
        let sent = granted(&mut actions, "mkdir -p ../x/z");
        assert!(
            matches!(sent.last(), Some(Message::UserBlocks(_))),
            "{sent:?}"
        );
        assert_eq!(
            actions.places().working,
            [PathBuf::from(r"D:\p\ws"), PathBuf::from(r"D:\p\x")]
        );
    }

    /// The words added to a Yes follow every result of the reply's calls, since a request's text
    /// must come after all its tool_result blocks (the Messages API's tool-use rules); the case of
    /// more than one call is not measured.
    #[test]
    fn words_added_to_a_yes_follow_every_result_of_the_reply() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let first = call("t1", "Bash", r#"{"command": "mkdir a"}"#);
        let second = call("t2", "Bash", r#"{"command": "mkdir b"}"#);
        let mut replies = vec![
            reply(vec![Content::Text("Done.".into())], "end_turn"),
            reply(
                vec![Content::ToolUse(first), Content::ToolUse(second)],
                "tool_use",
            ),
        ];
        let mut answers = vec![Answer::Yes, Answer::YesWith("Then report.".into())];
        let mut sent = Vec::new();
        let mut recorded = Vec::new();
        run_turn(
            &mut actions,
            &[Message::User("Go.".into())],
            &mut |messages| {
                sent.push(messages.to_vec());
                Ok(replies.pop().unwrap())
            },
            &mut |_, _| answers.pop().unwrap(),
            &mut |_| {},
            &Cancel::default(),
            &mut |message| {
                recorded.push(message.clone());
                Ok(())
            },
        )
        .unwrap();
        let ran = |id: &str| Content::ToolResult(ToolResult::ran(id, bash::NO_OUTPUT, Some(false)));
        assert_eq!(
            sent[1].last(),
            Some(&Message::UserBlocks(vec![
                ran("t1"),
                ran("t2"),
                Content::Text("Then report.".into()),
            ]))
        );
        assert_eq!(
            recorded[1..4],
            [
                Message::UserBlocks(vec![ran("t1")]),
                Message::UserBlocks(vec![ran("t2")]),
                Message::UserBlocks(vec![Content::Text("Then report.".into())]),
            ]
        );
    }

    /// A Write over an existing file the Session never read is refused with the read-first text
    /// where the Session may not read the file without asking, as outside the working directories
    /// in the default mode; nothing is written. the permission rule refuses it before the prompt (its
    /// unread_refused, after the static reading of the comparator's bundle and evidence
    /// 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc; a clearance record condition (4)).
    #[test]
    #[cfg(windows)]
    fn a_write_over_an_unread_file_it_may_not_read_is_refused() {
        let file = PathBuf::from(r"D:\p\other\unread.txt");
        let mut memory = Memory::default();
        memory.files.insert(file.clone(), b"old\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\other\\unread.txt", "content": "new\n"}"#,
        );
        assert_eq!(
            actions.check(&write),
            Check::Refuse(
                ToolResult::not_run(
                    "t1",
                    "<tool_use_error>File has not been read yet. Read it first before writing \
                     to it.</tool_use_error>"
                ),
                Report::Refused
            )
        );
        drop(actions);
        assert_eq!(memory.files[&file], b"old\n");
    }

    /// fixtures/authorization/prompt-choice-wrap-120x40-80x24.json, folder160 and folder161: the
    /// folder choice is offered for a folder of at most 160 characters; past that, choice 2 is the
    /// rule for the command's first word.
    #[test]
    fn a_folder_over_160_characters_is_offered_as_a_rule() {
        let root = PathBuf::from(format!(r"D:\{}\ws", "p".repeat(27)));
        for (length, offered) in [(126, true), (127, false)] {
            let mut memory = Memory::default();
            let places = Places {
                working: vec![root.clone()],
                home: None,
            };
            let mut actions = Actions::new(Policy::default(), places, &mut memory);
            let d = "d".repeat(length);
            let mkdir = call(
                "t1",
                "Bash",
                &format!(r#"{{"command": "mkdir -p {d}/marker"}}"#),
            );
            let Check::Ask(question) = actions.check(&mkdir) else {
                panic!("mkdir needs approval")
            };
            let folder = root.join(&d);
            assert_eq!(folder.display().to_string().chars().count(), length + 34);
            match offered {
                true => assert_eq!(question.offer, Offer::Directory(folder)),
                false => assert_eq!(
                    question.offer,
                    Offer::Rule(Rule::parse("Bash(mkdir *)").unwrap())
                ),
            }
        }
    }

    /// fixtures/authorization/write-over-and-edit-failures-print.json, unread.txt: a Write over a
    /// file the Session never read is decided as any Write. The default mode asks, and acceptEdits
    /// runs it with the update text.
    #[test]
    #[cfg(windows)]
    fn a_write_over_an_unread_file_is_decided_as_any_write() {
        let file = PathBuf::from(r"D:\p\ws\unread.txt");
        let mut memory = Memory::default();
        memory.files.insert(file.clone(), b"old\n".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let write = call(
            "t1",
            "Write",
            r#"{"file_path": "D:\\p\\ws\\unread.txt", "content": "new\n"}"#,
        );
        assert!(matches!(actions.check(&write), Check::Ask(_)));
        actions.set_mode(Mode::AcceptEdits);
        let Check::Run(grant) = actions.check(&write) else {
            panic!("acceptEdits runs a Write in the workspace")
        };
        let (result, report) = actions.run(&write, grant, &Cancel::default());
        assert_eq!(
            result,
            ToolResult::ran(
                "t1",
                r"The file D:\p\ws\unread.txt has been updated successfully. (file state is current in your context — no need to Read it back)",
                None
            )
        );
        assert!(matches!(report, Report::Ran { .. }), "{report:?}");
        drop(actions);
        assert_eq!(memory.files[&file], b"new\n");
    }

    /// fixtures/authorization/bash-prompt-amend-120x40.json: No with the user's words refuses the
    /// call with them as the reason, and the Turn goes on at once with no interruption; Yes with
    /// words runs the call and sends them after its result, in the same message.
    #[test]
    fn an_amended_answer_sends_the_users_words_with_the_result() {
        let said =
            "The user doesn't want to proceed with this tool use. The tool use was rejected \
                    (eg. if it was a file edit, the new_string was NOT written to the file). To \
                    tell you how to proceed, the user said:\nUse marker2 instead.";
        let cases = [
            (
                Answer::NoWith("Use marker2 instead.".into()),
                vec![Content::ToolResult(ToolResult::not_run("t1", said))],
                0,
            ),
            (
                Answer::YesWith("Then report the path.".into()),
                vec![
                    Content::ToolResult(ToolResult::ran("t1", bash::NO_OUTPUT, Some(false))),
                    Content::Text("Then report the path.".into()),
                ],
                1,
            ),
        ];
        for (answer, results, ran) in cases {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let bash = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
            let mut replies = vec![
                reply(vec![Content::Text("Done.".into())], "end_turn"),
                reply(vec![Content::ToolUse(bash)], "tool_use"),
            ];
            let mut sent = Vec::new();
            let turn = run_turn(
                &mut actions,
                &[Message::User("Make it.".into())],
                &mut |messages| {
                    sent.push(messages.to_vec());
                    Ok(replies.pop().unwrap())
                },
                &mut |_, _| answer.clone(),
                &mut |_| {},
                &Cancel::default(),
                &mut |_| Ok(()),
            )
            .unwrap();
            assert!(!turn.stopped, "{answer:?}");
            assert_eq!(sent.len(), 2, "{answer:?}");
            assert_eq!(sent[1].last(), Some(&Message::UserBlocks(results)));
            drop(actions);
            assert_eq!(memory.commands.len(), ran, "{answer:?}");
        }
    }

    /// A clear keeps every grant of the Session, as the comparator does. This test expected the
    /// folders of the launch and of a prompt's choice, and the read rule, to be dropped, which no
    /// fixture held; the pinned 2.1.337, measured on 2026-12-14 (ticket 34's comment of that day),
    /// keeps the `--add-dir` folder, the folders of the Bash and Write prompts' choices and of
    /// /add-dir, the read rule of the Read prompt's choice and the mode its Write choice set.
    #[test]
    #[cfg(windows)]
    fn clear_keeps_the_sessions_grants() {
        let mut base = places();
        let configured = PathBuf::from(r"D:\q\configured");
        base.working.push(configured.clone());
        let [launched, bash_folder, write_folder, edits_folder] =
            ["launched", "bash", "write", "edits"].map(|name| Path::new(r"D:\q").join(name));
        let read = call("read", "Read", r#"{"file_path":"D:\\q\\read\\a.txt"}"#);
        let bash = call("bash", "Bash", r#"{"command":"echo marker"}"#);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), base, &mut memory);
        assert!(actions.grant_directory(launched.clone()));
        actions
            .judged()
            .accept(&Offer::Directory(bash_folder.clone()));
        actions
            .judged()
            .accept(&Offer::SessionFolder(write_folder.clone()));
        actions
            .judged()
            .accept(&Offer::AcceptEditsIn(edits_folder.clone()));
        actions
            .judged()
            .accept(&Offer::ReadFolder(PathBuf::from(r"D:\q\read")));
        actions
            .judged()
            .accept(&Offer::Rule(Rule::parse("Bash(echo marker)").unwrap()));
        let before = actions.places();
        assert_eq!(
            before.additional(),
            [
                configured,
                launched,
                bash_folder,
                write_folder,
                edits_folder
            ]
        );
        actions.clear_session();
        assert_eq!(actions.places(), before);
        assert_eq!(actions.mode(), Mode::AcceptEdits);
        assert!(matches!(actions.check(&read), Check::Run(_)));
        assert!(matches!(actions.check(&bash), Check::Run(_)));
    }

    /// The primary working directory an answer granted is named among the additional ones of
    /// the next Session's environment message, where the grant put it, and a grant of it after
    /// the clear announces nothing: the comparator's first request after /clear lists it under
    /// ' - Additional working directories:', and its next grant sends no update (the same
    /// measurement).
    #[test]
    #[cfg(windows)]
    fn a_granted_primary_directory_is_named_after_a_clear() {
        let root = PathBuf::from(r"D:\p\ws");
        let [first, last] = ["first", "last"].map(|name| Path::new(r"D:\q").join(name));
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert_eq!(actions.advertised(), Vec::<PathBuf>::new());
        actions.judged().accept(&Offer::Directory(first.clone()));
        assert_eq!(
            actions.judged().accept(&Offer::Directory(root.clone())),
            (Grant::Rule(Source::Session), Some(root.clone()))
        );
        actions.judged().accept(&Offer::Directory(last.clone()));
        actions.clear_session();
        assert_eq!(actions.advertised(), [first, root.clone(), last]);
        assert_eq!(
            actions.judged().accept(&Offer::Directory(root)),
            (Grant::Rule(Source::Session), None)
        );
    }

    /// The granted primary directory stays where its grant put it among the additional ones
    /// when the /permissions panel removes a folder granted before it, one granted after it, or
    /// every one of them. The comparator keeps all granted folders in one map in the order of
    /// their grants (chunk-ck34z4n7.js, `additionalWorkingDirectories:new Map`); what it lists
    /// after such a removal was read there, not measured.
    #[test]
    fn a_granted_primary_directory_keeps_its_place_when_folders_are_removed() {
        use crate::application::policy::{Editor, Files, NotSaved};
        use crate::domain::permission::Kind;

        struct NoFiles;
        impl Files for NoFiles {
            fn add_rule(&mut self, _: Source, _: Kind, _: &Rule) -> Result<(), NotSaved> {
                unreachable!()
            }
            fn delete_rule(&mut self, _: Source, _: Kind, _: &Rule) -> Result<(), NotSaved> {
                unreachable!()
            }
            fn remember_directory(&mut self, _: &Path) -> Result<(), NotSaved> {
                unreachable!()
            }
            fn exists(&self, _: &Path) -> bool {
                unreachable!()
            }
            fn is_dir(&self, _: &Path) -> bool {
                unreachable!()
            }
        }

        let base = places();
        let root = base.root().unwrap().to_path_buf();
        let [first, last, extra] = ["first", "last", "extra"].map(PathBuf::from);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), base, &mut memory);
        let mut editor = Editor::new(actions.judgement(), Box::new(NoFiles));
        for dir in [&first, &root, &last, &extra] {
            actions.judged().accept(&Offer::Directory(dir.clone()));
        }

        assert!(editor.remove_directory(&extra));
        actions.clear_session();
        assert_eq!(
            actions.advertised(),
            [first.clone(), root.clone(), last.clone()]
        );
        assert!(editor.remove_directory(&first));
        actions.clear_session();
        assert_eq!(actions.advertised(), [root.clone(), last.clone()]);
        assert!(editor.remove_directory(&last));
        actions.clear_session();
        assert_eq!(actions.advertised(), std::slice::from_ref(&root));
        actions.judged().accept(&Offer::Directory(first.clone()));
        assert_eq!(actions.advertised(), [root, first]);
    }

    /// A path inside the workspace that leads outside through a link or a junction is judged by
    /// where it leads too, so it asks as an outside read does, naming the path asked for; a link
    /// that stays inside, or a workspace reached through a link, does not ask. Glob and Grep judge
    /// the folder they search the same way.
    #[test]
    #[cfg(windows)]
    fn an_indirect_path_does_not_widen_the_working_directories() {
        let mut memory = Memory {
            links: vec![
                (PathBuf::from(r"D:\p\ws\out"), PathBuf::from(r"D:\q\secret")),
                (PathBuf::from(r"D:\p\ws\in"), PathBuf::from(r"D:\p\ws\src")),
            ],
            ..Memory::default()
        };
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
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

    /// Read, Grep and Glob read the running Session's own saved tool results without the
    /// outside question, in every mode, in the shell and in print mode; another Session's
    /// folder, the journal beside it, a `..` out of it and a link in it that leads out still ask,
    /// a deny rule still denies and an ask rule still asks; a Write, an Edit and a command naming
    /// the folder get the answer they get without the allowance.
    #[test]
    #[cfg(windows)]
    fn a_session_reads_its_own_saved_tool_results() {
        let project = r"D:\prof\projects\key";
        let own = PathBuf::from(format!(r"{project}\s1\tool-results"));
        let saved = own.join("b1.txt");
        let other = PathBuf::from(format!(r"{project}\s2\tool-results\b1.txt"));
        let fresh = || Memory {
            files: HashMap::from([
                (saved.clone(), b"saved\n".to_vec()),
                (other.clone(), b"other\n".to_vec()),
            ]),
            folders: own_levels(&own),
            links: vec![(own.join("out"), PathBuf::from(r"D:\q\secret"))],
            ..Memory::default()
        };
        let quoted = |path: &Path| serde_json::to_string(&path.to_string_lossy()).unwrap();
        let read = |path: &Path| {
            call(
                "r",
                "Read",
                &format!(r#"{{"file_path": {}}}"#, quoted(path)),
            )
        };
        let search = |tool: &str, path: &Path| {
            let input = format!(r#"{{"pattern": "s", "path": {}}}"#, quoted(path));
            call("s", tool, &input)
        };
        let journal = PathBuf::from(format!(r"{project}\s1.jsonl"));
        let escape = PathBuf::from(format!(r"{project}\s1\tool-results\..\..\s1.jsonl"));
        for interactive in [false, true] {
            for mode in [
                Mode::Default,
                Mode::AcceptEdits,
                Mode::Plan,
                Mode::DontAsk,
                Mode::BypassPermissions,
            ] {
                let mut memory = fresh();
                let mut actions = Actions::new(Policy::default(), places(), &mut memory);
                if interactive {
                    actions = actions.interactive();
                }
                actions.set_session("s1", own.clone());
                actions.set_mode(mode);
                let allowed = match mode {
                    Mode::BypassPermissions => Grant::Mode,
                    _ => Grant::Workspace,
                };
                for call in [
                    read(&saved),
                    search("Grep", &own),
                    search("Grep", &saved),
                    search("Glob", &own),
                ] {
                    assert_eq!(
                        actions.check(&call),
                        Check::Run(allowed),
                        "{mode:?} {call:?}"
                    );
                }
                if mode == Mode::BypassPermissions {
                    continue;
                }
                for path in [
                    &other,
                    &other.parent().unwrap().to_path_buf(),
                    &journal,
                    &own.parent().unwrap().to_path_buf(),
                    &escape,
                    &own.join(r"out\key.txt"),
                ] {
                    let check = actions.check(&read(path));
                    let refused = match mode {
                        Mode::DontAsk => matches!(check, Check::ModeDenied(_)),
                        _ => matches!(
                            check,
                            Check::Ask(Question {
                                ask: Ask::Read(_),
                                ..
                            })
                        ),
                    };
                    assert!(refused, "{mode:?} {path:?}: {check:?}");
                }
            }
        }

        // The rules still hold.
        for (deny, ask) in [(true, false), (false, true)] {
            let rule = vec![Rule::parse("Read(//d/prof/**)").unwrap()];
            let settings = permission::SourceSettings {
                deny: if deny { rule.clone() } else { Vec::new() },
                ask: if ask { rule } else { Vec::new() },
                ..Default::default()
            };
            let policy = Policy::new(&Launch::default(), &[(Source::User, &settings)], true);
            let mut memory = fresh();
            let mut actions = Actions::new(policy, places(), &mut memory);
            actions.set_session("s1", own.clone());
            let check = actions.check(&read(&saved));
            match deny {
                true => assert!(
                    matches!(check, Check::Refuse(_, Report::Denied)),
                    "{check:?}"
                ),
                false => assert!(
                    matches!(check, Check::Ask(Question { ask: Ask::Rule, .. })),
                    "{check:?}"
                ),
            }
            let check = actions.check(&search("Grep", &own));
            match deny {
                true => assert!(
                    matches!(check, Check::Refuse(_, Report::Denied)),
                    "{check:?}"
                ),
                false => assert!(matches!(check, Check::Ask(_)), "{check:?}"),
            }
        }

        // A change or a command keeps the answer it gets without the allowance.
        let changes = [
            call(
                "w",
                "Write",
                &format!(
                    r#"{{"file_path": {}, "content": "x\n"}}"#,
                    quoted(&own.join("new.txt"))
                ),
            ),
            call(
                "e",
                "Edit",
                &format!(
                    r#"{{"file_path": {}, "old_string": "saved", "new_string": "x"}}"#,
                    quoted(&saved)
                ),
            ),
            call(
                "b",
                "Bash",
                &format!(
                    r#"{{"command": {}}}"#,
                    quoted(Path::new(&format!("cat '{}'", saved.display())))
                ),
            ),
        ];
        for interactive in [false, true] {
            for call in &changes {
                let answer = |session: bool| {
                    let mut memory = fresh();
                    let mut actions = Actions::new(Policy::default(), places(), &mut memory);
                    if interactive {
                        actions = actions.interactive();
                    }
                    if session {
                        actions.set_session("s1", own.clone());
                    }
                    let check = actions.check(call);
                    assert!(!matches!(check, Check::Run(_)), "{call:?}: {check:?}");
                    check
                };
                assert_eq!(answer(true), answer(false), "{call:?}");
            }
        }

        // Only `{sessionId}/tool-results` of the Session's own identifier is its own.
        let mut memory = fresh();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        actions.set_session("s2", own.clone());
        assert!(matches!(actions.check(&read(&saved)), Check::Ask(_)));
    }

    /// `own` and the three folders above it, up to `projects`.
    fn own_levels(own: &Path) -> Vec<PathBuf> {
        own.ancestors().take(4).map(Path::to_path_buf).collect()
    }

    /// The own folder holds only where it resolves to the resolved `projects` folder joined with
    /// the same three names: a junction at `tool-results`, at `{sessionId}` or at the project key
    /// grants nothing. A missing target is judged by its nearest existing ancestor, so one behind
    /// a link that leads out asks, while a missing file in the folder, or in a folder not made
    /// yet, does not. Grep and Glob given a place above the folder ask, and a Session identifier
    /// with `..` or a separator has no own folder.
    #[test]
    #[cfg(windows)]
    fn a_link_at_or_above_the_own_folder_grants_nothing() {
        let project = PathBuf::from(r"D:\prof\projects\key");
        let session = project.join("s1");
        let own = session.join("tool-results");
        let saved = own.join("b1.txt");
        let secret = PathBuf::from(r"D:\q\secret");
        let memory = |folders: Vec<PathBuf>, links: Vec<(PathBuf, PathBuf)>, missing| Memory {
            files: HashMap::from([(saved.clone(), b"saved\n".to_vec())]),
            folders,
            links,
            missing,
            ..Memory::default()
        };
        let linked = |link: &Path| {
            memory(
                own_levels(&own),
                vec![(link.into(), secret.clone())],
                vec![],
            )
        };
        let quoted = |path: &Path| serde_json::to_string(&path.to_string_lossy()).unwrap();
        let read = |path: &Path| {
            let input = format!(r#"{{"file_path": {}}}"#, quoted(path));
            call("r", "Read", &input)
        };
        let search = |tool: &str, path: &Path| {
            let input = format!(r#"{{"pattern": "s", "path": {}}}"#, quoted(path));
            call("s", tool, &input)
        };
        let check = |mut memory: Memory, id: &str, folder: &Path, mode: Mode, call: &ToolUse| {
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            actions.set_session(id, folder.to_path_buf());
            actions.set_mode(mode);
            actions.check(call)
        };
        let asks = |check: Check, mode: Mode, call: &ToolUse| match (mode, check) {
            (Mode::DontAsk, Check::ModeDenied(_)) => {}
            (Mode::Default, Check::Ask(question)) => {
                match (&question.ask, call.text("file_path")) {
                    (Ask::Read(asked), Some(path)) => assert_eq!(asked, Path::new(path)),
                    (Ask::Read(_), None) => {}
                    (ask, _) => panic!("{call:?}: {ask:?}"),
                }
            }
            (mode, check) => panic!("{mode:?} {call:?}: {check:?}"),
        };
        let glob_above = call(
            "g",
            "Glob",
            &serde_json::json!({"pattern": format!(r"{}\**\*.txt", session.display())}).to_string(),
        );
        for mode in [Mode::Default, Mode::DontAsk] {
            let base = || memory(own_levels(&own), vec![], vec![]);
            // The plain folder holds, an existing file and a missing one alike.
            for call in [
                read(&saved),
                read(&own.join("gone.txt")),
                search("Grep", &own),
            ] {
                let ran = check(base(), "s1", &own, mode, &call);
                assert_eq!(ran, Check::Run(Grant::Workspace), "{mode:?} {call:?}");
            }
            // A junction at each level below `projects`.
            for link in [&own, &session, &project] {
                for call in [read(&saved), search("Grep", &own), search("Glob", &own)] {
                    asks(check(linked(link), "s1", &own, mode, &call), mode, &call);
                }
            }
            // A missing target behind a link inside the folder.
            let out = own.join("out");
            let gone = out.join("missing.txt");
            let behind = || {
                memory(
                    own_levels(&own),
                    vec![(out.clone(), secret.clone())],
                    vec![gone.clone()],
                )
            };
            let call = read(&gone);
            asks(check(behind(), "s1", &own, mode, &call), mode, &call);
            // The own folder not made yet: a file in it is missing, unless `{sessionId}` leads out.
            let fresh = own.join("new.txt");
            let levels = own_levels(&own)[1..].to_vec();
            let call = read(&fresh);
            let ran = check(
                memory(levels.clone(), vec![], vec![]),
                "s1",
                &own,
                mode,
                &call,
            );
            assert_eq!(ran, Check::Run(Grant::Workspace), "{mode:?}");
            let away = memory(
                levels,
                vec![(session.clone(), secret.clone())],
                vec![fresh.clone(), own.clone()],
            );
            asks(check(away, "s1", &own, mode, &call), mode, &call);
            // A place above the folder: the target itself must be inside it.
            for call in [
                search("Grep", &session),
                search("Glob", &session),
                search("Grep", &project),
                glob_above.clone(),
            ] {
                asks(check(base(), "s1", &own, mode, &call), mode, &call);
            }
            // An identifier with `..` or a separator.
            let dotted = project.join(r"..\tool-results");
            for (id, folder) in [("..", &dotted), (r"key\s1", &own), ("..", &own)] {
                let call = read(&saved);
                asks(check(base(), id, folder, mode, &call), mode, &call);
            }
        }
    }

    /// grep-glob-default-mode-120x40.json, remember. Either search offers the same Read
    /// grant. It adds no working directory and covers neither a sibling nor a fresh launch.
    #[test]
    #[cfg(windows)]
    fn grep_glob_default_mode_grants_only_the_read_folder() {
        let folder = PathBuf::from(r"D:\p\outside");
        let searches = ["Grep", "Glob"]
            .map(|tool| call("s", tool, r#"{"pattern":"x","path":"D:\\p\\outside"}"#));
        let read = call("r", "Read", r#"{"file_path":"D:\\p\\outside\\a.txt"}"#);
        let other = call("o", "Glob", r#"{"pattern":"*","path":"D:\\p\\other"}"#);
        let mut memory = Memory::default();
        memory.folders.push(folder.clone());
        for search in &searches {
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let Check::Ask(question) = actions.check(search) else {
                panic!("an outside search asks")
            };
            assert_eq!(question.offer, Offer::ReadFolder(folder.clone()));
            let grant = Grant::Rule(Source::Session);
            assert_eq!(actions.judged().accept(&question.offer), (grant, None));
            for call in [&searches[0], &searches[1], &read] {
                assert_eq!(actions.check(call), Check::Run(grant));
            }
            assert!(actions.advertised().is_empty());
            assert!(matches!(actions.check(&other), Check::Ask(_)));
        }
    }

    /// The read prompt's second choice lets the Session read the folder without asking again;
    /// a read an ask rule matches offers acceptEdits, then Yes and No only once it is on.
    #[test]
    #[cfg(windows)]
    fn the_read_prompts_choices_grant_the_folder_or_accept_edits() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let outside = call("t1", "Read", r#"{"file_path": "D:\\p\\notes\\a.txt"}"#);
        let Check::Ask(question) = actions.check(&outside) else {
            panic!("an outside read asks")
        };
        assert_eq!(
            actions.judged().accept(&question.offer).0,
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
        actions.judged().accept(&question.offer);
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
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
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

    #[test]
    #[cfg(windows)]
    fn read_allow_large_has_a_ceiling() {
        let mut memory = Memory::default();
        let file = Path::new(r"D:\p\ws\large.txt");
        // c3o floors the room to 116,899 tokens before xzi converts it to bytes.
        let cap = read::byte_limit(file, None, true).unwrap();
        assert_eq!(cap, 1_052_091);
        let mut bytes = vec![b'x'; cap as usize];
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let read = call(
            "r",
            "Read",
            r#"{"file_path":"large.txt","allow_large":true}"#,
        );
        actions.effects.write(file, &bytes).unwrap();
        let cancel = Cancel::default();
        assert_eq!(
            actions
                .run(&read, Grant::Workspace, &cancel)
                .0
                .content
                .len(),
            bytes.len() + 2
        );
        bytes.push(b'x');
        actions.effects.write(file, &bytes).unwrap();
        let (result, report) = actions.run(&read, Grant::Workspace, &cancel);
        assert_eq!(report, Report::Refused);
        assert!(result
            .content
            .starts_with("File content (1MB) exceeds maximum allowed size (1MB)."));
        assert!(result.content.contains("Even with allow_large"));
        assert!(!result.content.contains("call Read again"));
    }

    /// On Windows an exclusive file lock permits querying the size but blocks data reads.
    #[test]
    #[cfg(windows)]
    fn read_checks_size_before_loading() {
        use crate::adapters::output::profile::tests::Scratch;
        use crate::adapters::output::tools::Local;
        let root = Scratch::new("read-size");
        let path = root.0.join("big.txt");
        let file = std::fs::File::create_new(&path).unwrap();
        file.set_len(300_042).unwrap();
        file.try_lock().unwrap();
        let effects: Box<dyn Effects + Send> = Box::new(Local::new(|_| None, false));
        let mut actions = Actions::new(Policy::default(), places(), effects);
        let input = serde_json::json!({"file_path": path});
        let read = call("r", "Read", &input.to_string());
        let (result, report) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(report, Report::Refused);
        assert!(
            result.content.starts_with("File content (293KB) exceeds"),
            "{result:?}"
        );
    }

    /// Outside the Workspace, Edit and Write require a prior Read. Approve a single
    /// Read at a time so the folder itself stays outside the Session's grants.
    #[test]
    #[cfg(windows)]
    fn read_refusals_preserve_edit_and_write_state() {
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        for name in ["large.txt", "image.bmp"] {
            let path = Path::new(r"D:\p\outside").join(name);
            let mut bytes = b"first\n".to_vec();
            if name == "large.txt" {
                bytes.resize(256 * 1024 + 1, b'x');
            }
            actions.effects.write(&path, &bytes).unwrap();
            let read = call(
                "r",
                "Read",
                &serde_json::json!({"file_path": path}).to_string(),
            );
            let changes = [
                call(
                    "e",
                    "Edit",
                    &serde_json::json!({
                        "file_path": path, "old_string": "first", "new_string": "last"
                    })
                    .to_string(),
                ),
                call(
                    "w",
                    "Write",
                    &serde_json::json!({"file_path": path, "content": "new"}).to_string(),
                ),
            ];
            let once = Grant::Rule(Source::Session);
            let cancel = Cancel::default();
            let before = actions.judged().clone();
            let (result, report) = match actions.check(&read) {
                Check::Ask(_) => actions.run(&read, once, &cancel),
                Check::Refuse(result, report) => (result, report),
                other => panic!("{other:?}"),
            };
            assert_eq!(report, Report::Refused, "{name}");
            assert_eq!(*actions.judged(), before, "{name}");
            assert!(result.content.contains(if name == "large.txt" {
                "exceeds maximum allowed size"
            } else {
                "a binary .bmp file"
            }));
            for change in &changes {
                assert_eq!(
                    actions.check(change),
                    Check::Refuse(
                        ToolResult::not_run(
                            &change.id,
                            format!("<tool_use_error>{NOT_READ}</tool_use_error>")
                        ),
                        Report::Refused,
                    )
                );
            }
            if name == "large.txt" {
                let mut retry = read.clone();
                retry.input.insert("limit".into(), 1.into());
                assert_eq!(actions.run(&retry, once, &cancel).0.content, "1\tfirst");
                assert_eq!(actions.run(&read, once, &cancel).1, Report::Refused);
                for change in &changes {
                    assert!(matches!(actions.check(change), Check::Ask(_)));
                }
                bytes.push(b'y');
                actions.effects.write(&path, &bytes).unwrap();
                assert_eq!(actions.run(&read, once, &cancel).1, Report::Refused);
                for change in &changes {
                    assert!(
                        matches!(actions.check(change), Check::Refuse(result, Report::Refused)
                        if result.content.contains(CHANGED_SINCE_READ))
                    );
                }
            }
        }
    }

    /// Read's validateInput checks the extension, and J2t passes the byte cap to iht only
    /// without a line limit. Neither error reaches J2t's readFileState update
    /// (chunk-apeq4vjx.js, chunk-z262zky7.js CW and chunk-m10az2rm.js).
    #[test]
    #[cfg(windows)]
    fn read_errors_leave_the_file_unread() {
        let mut memory = Memory::default();
        let large = PathBuf::from(r"D:\p\ws\large.txt");
        let binary = PathBuf::from(r"D:\p\ws\archive.ZIP");
        let mut bytes = vec![b'x'; 256 * 1024 + 1];
        bytes[..2].copy_from_slice(b"a\n");
        memory.files.insert(large.clone(), bytes);
        memory.files.insert(binary.clone(), b"text".to_vec());
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let mut run = |input| {
            let read = call("t1", "Read", input);
            actions.run(&read, Grant::Workspace, &Cancel::default())
        };
        let (result, report) = run(r#"{"file_path":"archive.ZIP"}"#);
        assert_eq!(report, Report::Refused);
        assert!(result.content.contains("a binary .zip file"));
        let (result, report) = run(r#"{"file_path":"large.txt","offset":2}"#);
        assert_eq!(report, Report::Refused);
        assert!(result.content.starts_with("File content (256KB) exceeds"));
        assert!(!actions.was_read(&binary));
        assert!(!actions.was_read(&large));

        let read = call("t1", "Read", r#"{"file_path":"large.txt","limit":1}"#);
        let (result, _) = actions.run(&read, Grant::Workspace, &Cancel::default());
        assert_eq!(result, ToolResult::ran("t1", "1\ta", None));
    }

    /// A Read of a folder or of a missing file gives the comparator's texts as error results,
    /// a picture an image, and the offset and limit select lines.
    #[test]
    #[cfg(windows)]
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

    /// fixtures/authorization/prompt-choice-wrap-120x40-80x24.json: for a single command whose
    /// first two words are plain command/subcommand words (`{w1} {w2} --probe`), choice 2 offers
    /// and saves the two-word prefix `Bash({w1} {w2} *)`, while the folder cases keep their folder
    /// offer up to 160 characters and fall back to `Bash(mkdir *)` past it. Unmeasured shapes (one
    /// word, flag as second word, compound command, path in first or second word) keep Ryuzi's
    /// existing first-word rule. The saved two-word rule covers the same two words and does not
    /// cover a different second word or the same two words inside a compound command.
    #[test]
    fn choice_two_offers_the_measured_two_word_bash_prefix_and_bounds_what_it_covers() {
        let words = |w1: usize, w2: usize| {
            (
                format!("c08wrap-{}", "a".repeat(w1 - 8)),
                format!("sub-{}", "b".repeat(w2 - 4)),
            )
        };
        // All six rule cases of prompt-choice-wrap-120x40-80x24.json.
        for (l1, l2) in [(40, 40), (40, 41), (41, 41), (48, 49), (20, 21)] {
            let (w1, w2) = words(l1, l2);
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let cmd = call(
                "t1",
                "Bash",
                &format!(r#"{{"command": "{w1} {w2} --probe"}}"#),
            );
            let Check::Ask(question) = actions.check(&cmd) else {
                panic!("command needs approval")
            };
            assert_eq!(
                question.offer,
                Offer::Rule(Rule::parse(&format!("Bash({w1} {w2} *)")).unwrap())
            );
        }

        // Folder cases of prompt-choice-wrap-120x40-80x24.json: folder114, folder160, folder161,
        // and bash80-L30/L36/L44 keep their folder choice up to 160 chars and Bash(mkdir *) past it.
        let root = PathBuf::from(format!(r"D:\{}\ws", "p".repeat(27)));
        for (d_len, over_cap) in [(80, false), (126, false), (127, true)] {
            let mut memory = Memory::default();
            let places = Places {
                working: vec![root.clone()],
                home: None,
            };
            let mut actions = Actions::new(Policy::default(), places, &mut memory);
            let d = "d".repeat(d_len);
            let mkdir = call(
                "t1",
                "Bash",
                &format!(r#"{{"command": "mkdir -p {d}/marker"}}"#),
            );
            let Check::Ask(question) = actions.check(&mkdir) else {
                panic!("mkdir needs approval")
            };
            match over_cap {
                false => assert_eq!(question.offer, Offer::Directory(root.join(&d))),
                true => assert_eq!(
                    question.offer,
                    Offer::Rule(Rule::parse("Bash(mkdir *)").unwrap())
                ),
            }
        }
        for root_len in [30usize, 36, 44] {
            let ws = PathBuf::from(format!(r"D:\{}\ws", "p".repeat(root_len - 3)));
            let mut memory = Memory::default();
            let places = Places {
                working: vec![ws.clone()],
                home: None,
            };
            let mut actions = Actions::new(Policy::default(), places, &mut memory);
            let mkdir = call("t1", "Bash", r#"{"command": "mkdir marker"}"#);
            let Check::Ask(question) = actions.check(&mkdir) else {
                panic!("mkdir marker needs approval")
            };
            assert_eq!(question.offer, Offer::Directory(ws));
        }

        // Unmeasured shapes leave Ryuzi's existing first-word rule unchanged.
        for (command, expected) in [
            ("c08wrap", "Bash(c08wrap *)"),
            ("ping -n 1 127.0.0.1", "Bash(ping *)"),
            ("c08wrap --probe", "Bash(c08wrap *)"),
            ("c08wrap sub --probe && other", "Bash(c08wrap *)"),
            ("echo ok && c08wrap sub --probe", "Bash(c08wrap *)"),
            ("./c08wrap sub --probe", "Bash(./c08wrap *)"),
            ("c08wrap dir/sub --probe", "Bash(c08wrap *)"),
            ("c08wrap dir\\sub --probe", "Bash(c08wrap *)"),
            ("c08wrap script.py --probe", "Bash(c08wrap *)"),
        ] {
            let mut memory = Memory::default();
            let mut actions = Actions::new(Policy::default(), places(), &mut memory);
            let input = serde_json::json!({ "command": command }).to_string();
            let cmd = call("t1", "Bash", &input);
            let Check::Ask(question) = actions.check(&cmd) else {
                panic!("{command} needs approval")
            };
            assert_eq!(
                question.offer,
                Offer::Rule(Rule::parse(expected).unwrap()),
                "{command}"
            );
        }

        // Once saved, the two-word rule allows the same two words and does not allow a different
        // second word or the same two words inside a compound command.
        let (w1, w2) = words(40, 40);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        let probe = call(
            "t1",
            "Bash",
            &format!(r#"{{"command": "{w1} {w2} --probe"}}"#),
        );
        let Check::Ask(question) = actions.check(&probe) else {
            panic!("probe needs approval")
        };
        let (grant, added) = judged(&actions.judgement()).accept(&question.offer);
        assert_eq!(grant, Grant::Rule(crate::domain::permission::Source::Local));
        assert!(added.is_none());

        assert_eq!(
            actions.check(&probe),
            Check::Run(Grant::Rule(crate::domain::permission::Source::Local))
        );
        let other_flag = call(
            "t2",
            "Bash",
            &format!(r#"{{"command": "{w1} {w2} --other"}}"#),
        );
        assert_eq!(
            actions.check(&other_flag),
            Check::Run(Grant::Rule(crate::domain::permission::Source::Local))
        );
        for uncovered in [
            format!("{w1} other --probe"),
            format!("{w1} {w2}x --probe"),
            format!("{w1} {w2} --probe && other-cmd"),
            format!("other-cmd && {w1} {w2} --probe"),
            format!("{w1} {w2} --probe; other-cmd"),
            format!("{w1} {w2} --probe && {w1} other --probe"),
        ] {
            let cmd = call("t3", "Bash", &format!(r#"{{"command": "{uncovered}"}}"#));
            assert!(
                matches!(actions.check(&cmd), Check::Ask(_)),
                "saved two-word rule must not cover {uncovered:?}"
            );
        }
    }

    /// Without a workspace to judge calls against, no tool is offered and every call is refused.
    #[test]
    fn without_a_workspace_no_tool_is_offered() {
        let mut memory = Memory::default();
        let empty = Places {
            working: vec![PathBuf::new()],
            home: None,
        };
        let mut actions = Actions::new(Policy::default(), empty, &mut memory);
        assert!(actions.offered().is_empty());
        let read = call("t1", "Read", r#"{"file_path": "D:\\p\\ws\\a.txt"}"#);
        assert!(matches!(
            actions.check(&read),
            Check::Refuse(_, Report::Refused)
        ));
    }
}
