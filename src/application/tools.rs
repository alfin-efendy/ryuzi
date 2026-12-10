//! A Turn's Actions (plans/001-product-design.md "One turn through the layers"; ADR 0025): the
//! tools Ryuzi offers, the decision for each tool_use before any effect, its execution or its
//! refusal, and the loop that answers a reply's tool uses with their results in the next request
//! to the same destination. The short results keep the comparator's wording, with Ryuzi's name in
//! their identity spans; tool descriptions are Ryuzi's own.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::domain::action::{Content, Outcome, ToolResult, ToolUse};
use crate::domain::permission::{
    self, Ask, Call, Decision, Denial, Grant, Mode, Places, Policy, Rule, Source,
};
use crate::domain::session::Message;
use crate::domain::turn::{Reply, TurnError};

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
pub const TOOLS: [ToolSpec; 4] = [
    ToolSpec {
        name: "Bash",
        description: "Runs a shell command in the workspace with Git Bash and returns what it \
                      printed. Describe what the command does in a few words.",
        schema: r#"{"type":"object","properties":{"command":{"type":"string","description":"The command to run"},"description":{"type":"string","description":"What the command does, in a few words"}},"required":["command"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Edit",
        description: "Replaces an exact string in a file that was read in this session: one \
                      occurrence, or every occurrence with replace_all.",
        schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"old_string":{"type":"string","description":"The text to replace"},"new_string":{"type":"string","description":"The text to put in its place"},"replace_all":{"type":"boolean","default":false,"description":"Replace every occurrence of old_string"}},"required":["file_path","old_string","new_string"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Read",
        description: "Reads a file and returns its lines, each numbered from 1.",
        schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"}},"required":["file_path"],"additionalProperties":false}"#,
    },
    ToolSpec {
        name: "Write",
        description: "Writes a file with the given content, creating it if it does not exist.",
        schema: r#"{"type":"object","properties":{"file_path":{"type":"string","description":"The absolute path of the file"},"content":{"type":"string","description":"The file's whole content"}},"required":["file_path","content"],"additionalProperties":false}"#,
    },
];

/// `call` as the comparator's input parsing leaves it, before its records, its decision and its
/// next request see it: the members its tool's schema names in the schema's order, a default the
/// schema gives for a missing member added in its place, then any other member as streamed
/// (P20 differential, evidence in the clearance: a streamed `{description, command}` is reported
/// as `{command, description}`, and an Edit gains `replace_all: false`). A tool Ryuzi does not
/// run is left as streamed.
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
/// A Bash call that printed nothing.
const NO_OUTPUT: &str = "(Bash completed with no output)";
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

/// A finished shell command: what it printed, its exit code, and whether it was stopped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShellRun {
    pub stdout: String,
    pub stderr: String,
    pub code: Option<i32>,
    pub interrupted: bool,
}

/// The effects of Actions, behind a port: the shell and the files.
pub trait Effects {
    /// Whether the shell the Bash tool runs is available.
    fn has_shell(&self) -> bool;
    /// Runs `command` in the shell in `cwd` until it ends, or until `cancel` is set, when its
    /// whole process tree is ended.
    fn bash(&mut self, command: &str, cwd: &Path, cancel: &Cancel) -> Result<ShellRun, String>;
    /// The bytes of the file at `path`.
    fn read(&mut self, path: &Path) -> io::Result<Vec<u8>>;
    /// Writes `content` to `path`, making its folder if it is missing.
    fn write(&mut self, path: &Path, content: &[u8]) -> io::Result<()>;
    /// Whether something exists at `path`.
    fn exists(&self, path: &Path) -> bool;
    /// Whether `path` is an existing directory.
    fn is_dir(&self, path: &Path) -> bool;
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
    /// Switches the Session to acceptEdits: for a file change.
    AcceptEdits,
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

    fn bash(&mut self, command: &str, cwd: &Path, cancel: &Cancel) -> Result<ShellRun, String> {
        (**self).bash(command, cwd, cancel)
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
}

/// What a running Turn reports about its calls.
#[derive(Debug, Clone, Copy)]
pub enum Step<'a> {
    /// A call is about to run.
    Running,
    /// A call ran or was refused: its result, and how it is reported.
    Answered(&'a ToolUse, &'a ToolResult, &'a Report),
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
/// may have, and the files read so far, which Edit may change.
pub struct Actions<E: Effects> {
    policy: Policy,
    places: Places,
    effects: E,
    read: Vec<PathBuf>,
}

impl<E: Effects> Actions<E> {
    pub fn new(policy: Policy, places: Places, effects: E) -> Actions<E> {
        Actions {
            policy,
            places,
            effects,
            read: Vec::new(),
        }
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
        let offer = match (&ask, call.name.as_str()) {
            (Ask::ShellPath { path, .. }, _) => {
                let dir = match self.effects.is_dir(path) {
                    true => path.clone(),
                    false => path
                        .parent()
                        .map_or_else(|| path.clone(), Path::to_path_buf),
                };
                Offer::Directory(dir)
            }
            (Ask::Command(part), _) => lasting_rule(part).map_or(Offer::Nothing, Offer::Rule),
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
            Offer::Nothing => (Grant::Rule(Source::Session), None),
        }
    }

    pub fn mode(&self) -> Mode {
        self.policy.mode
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
        let path = call
            .text("file_path")
            .map(|path| self.places.resolve(Path::new(path)));
        let decision = match (name, call.text("command"), path.as_deref()) {
            ("Bash", Some(command), _) => self.policy.decide(Call::Bash(command), &self.places),
            ("Write" | "Edit", _, Some(path)) => self
                .policy
                .decide(Call::Edit { tool: name, path }, &self.places),
            ("Read", _, Some(path)) => self.policy.decide(Call::Read(path), &self.places),
            _ => {
                let text = format!(
                    "<tool_use_error>InputValidationError: {name} failed due to missing or \
                     invalid input</tool_use_error>"
                );
                return Check::Refuse(ToolResult::not_run(&call.id, text), Report::Refused);
            }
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
        let ran = |content: String, is_error: Option<bool>| ToolResult {
            tool_use_id: call.id.clone(),
            content,
            outcome: Outcome::Ran(is_error),
        };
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
                match self.effects.bash(command, &cwd, cancel) {
                    Ok(run) if run.interrupted => {
                        (ToolResult::not_run(&call.id, REJECTED), Report::Rejected)
                    }
                    Ok(run) => {
                        let text = shell_text(&run);
                        let result = ran(text, Some(run.code != Some(0)));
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
            ("Read", Some(path)) => match self.effects.read(&path) {
                Ok(bytes) => {
                    self.read.push(path);
                    let text = String::from_utf8_lossy(&bytes);
                    (
                        ran(numbered(&text), None),
                        Report::Ran { grant, shell: None },
                    )
                }
                Err(_) => failed(format!("File does not exist. {}", path.display())),
            },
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

/// A shell command's result text, as the comparator maps its output (static reading of its
/// bundle, chunk-apeq4vjx.js; P20 differential evidence 61488211-c61f-4abc-af5f-506be06e21b6,
/// bash-repeat-approval-120x40, where ping's leading CRLF is dropped): stdout without its leading
/// blank lines and trailing whitespace, then stderr trimmed, each when not empty; or the no-output
/// text.
fn shell_text(run: &ShellRun) -> String {
    let parts: Vec<&str> = [
        without_leading_blank_lines(&run.stdout).trim_end(),
        run.stderr.trim(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect();
    match parts.is_empty() {
        true => NO_OUTPUT.to_owned(),
        false => parts.join("\n"),
    }
}

/// `text` from the line after its last blank line before the first visible character: the
/// leading whitespace up to its last line break goes, the indentation of the first line stays.
fn without_leading_blank_lines(text: &str) -> &str {
    let leading = text.len() - text.trim_start().len();
    match text[..leading].rfind('\n') {
        Some(at) => &text[at + 1..],
        None => text,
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
fn numbered(text: &str) -> String {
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
/// for tool use, decides each of its calls before any effect, runs or refuses it, reports it to
/// `observe`, and sends the results with the next request, followed by a system message naming
/// any working directory an answer added. A call that needs approval is put to `ask`. A call the
/// user refuses, or one interrupted by `cancel`, gets the rejection, each later call of the same
/// reply gets the cancellation without running, and the Turn stops there without another request.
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
                Content::ToolUse(call) => Some(call.clone()),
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
            stopped = report == Report::Rejected;
        }
        let mut messages = vec![Message::UserBlocks(results)];
        if !directories.is_empty() {
            let update = Message::System(directories_added(&directories));
            record(&update)?;
            messages.push(update);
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
    use crate::domain::permission::Launch;
    use crate::domain::turn::{Timeline, Usage};
    use std::collections::HashMap;
    use std::time::Instant;

    /// Effects in memory: files, folders, and a shell whose commands print nothing.
    #[derive(Default)]
    struct Memory {
        files: HashMap<PathBuf, Vec<u8>>,
        folders: Vec<PathBuf>,
        commands: Vec<String>,
    }

    impl Effects for &mut Memory {
        fn has_shell(&self) -> bool {
            true
        }

        fn bash(&mut self, command: &str, _: &Path, cancel: &Cancel) -> Result<ShellRun, String> {
            self.commands.push(command.to_owned());
            Ok(ShellRun {
                code: Some(0),
                interrupted: cancel.is_cancelled(),
                ..ShellRun::default()
            })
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
        let glob = call("t2", "Glob", r#"{"pattern": "*"}"#);
        assert!(matches!(
            actions.check(&glob),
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

    /// A shell command's text drops stdout's leading blank lines and trailing whitespace, as ping's
    /// leading CRLF goes; stderr is trimmed; nothing printed gives the no-output text.
    #[test]
    fn a_commands_text_drops_its_leading_blank_lines() {
        let run = |stdout: &str, stderr: &str| ShellRun {
            stdout: stdout.into(),
            stderr: stderr.into(),
            code: Some(0),
            interrupted: false,
        };
        assert_eq!(
            shell_text(&run("\r\nPinging 127.0.0.1\r\n    Minimum = 0ms\r\n", "")),
            "Pinging 127.0.0.1\r\n    Minimum = 0ms"
        );
        assert_eq!(shell_text(&run(" \n\n  indented\n", "")), "  indented");
        assert_eq!(shell_text(&run("out\n", "\n err \n")), "out\nerr");
        assert_eq!(shell_text(&run("\r\n", " ")), NO_OUTPUT);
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
