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
    Ask, Call, Decision, Denial, Grant, Mode, Places, Policy, Rule, Source,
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
    fn read(&mut self, path: &Path) -> io::Result<String>;
    /// Writes `content` to `path`, making its folder if it is missing.
    fn write(&mut self, path: &Path, content: &str) -> io::Result<()>;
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
    /// It needs approval for this reason.
    Ask(Ask),
}

/// An answer to a call that needs approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Nobody can be asked, as in print mode: the call is denied with the reason's text.
    Unanswerable,
    /// Run it.
    Yes,
    /// Run it, and allow what [`lasting_rule`] names for its reason from now on; a reason with no
    /// such rule allows this call only (fixtures/authorization/bash-repeat-approval-120x40.json).
    Always,
    /// Run it, and switch the Session to acceptEdits (the Edit prompt's second choice,
    /// fixtures/authorization/prompt-digits-and-mode-cycle-120x40.json).
    AcceptEdits,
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

    fn read(&mut self, path: &Path) -> io::Result<String> {
        (**self).read(path)
    }

    fn write(&mut self, path: &Path, content: &str) -> io::Result<()> {
        (**self).write(path, content)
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

/// The rule a prompt's second choice saves for a call that needs approval for `ask`: for a
/// command without a path target, its first word with a wildcard, `Bash(ping *)`; none for a
/// command that changes a path in a working directory, which that choice allows once
/// (fixtures/authorization/bash-repeat-approval-120x40.json).
pub fn lasting_rule(ask: &Ask) -> Option<Rule> {
    let Ask::Command(part) = ask else {
        return None;
    };
    let word = part.split_whitespace().next()?;
    Some(Rule {
        tool: "Bash".to_owned(),
        content: Some(format!("{word} *")),
    })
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

    pub fn mode(&self) -> Mode {
        self.policy.mode
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.policy.mode = mode;
    }

    pub fn policy_mut(&mut self) -> &mut Policy {
        &mut self.policy
    }

    pub fn places(&self) -> &Places {
        &self.places
    }

    /// The tools offered: those Ryuzi runs, less any a deny rule disables, and Bash only with a
    /// shell.
    pub fn offered(&self) -> Vec<ToolSpec> {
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
            Decision::Ask(ask) => Check::Ask(ask),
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
                let cwd = self.places.working.first().cloned().unwrap_or_default();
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
            ("Write", Some(path)) => {
                if path.exists() && !self.read.contains(&path) {
                    return failed(
                        "File has not been read yet. Read it first before writing to it.".into(),
                    );
                }
                let content = call.text("content").unwrap_or_default();
                match self.effects.write(&path, content) {
                    Ok(()) => {
                        self.read.push(path.clone());
                        let text = format!(
                            "File created successfully at: {} (file state is current in your \
                             context — no need to Read it back)",
                            path.display()
                        );
                        (ran(text, None), Report::Ran { grant, shell: None })
                    }
                    Err(error) => failed(error.to_string()),
                }
            }
            ("Read", Some(path)) => match self.effects.read(&path) {
                Ok(text) => {
                    self.read.push(path);
                    (
                        ran(numbered(&text), None),
                        Report::Ran { grant, shell: None },
                    )
                }
                Err(_) => failed(format!("File does not exist. {}", path.display())),
            },
            ("Edit", Some(path)) => {
                if !self.read.contains(&path) {
                    return failed(
                        "File has not been read yet. Read it first before writing to it.".into(),
                    );
                }
                let old = call.text("old_string").unwrap_or_default();
                let new = call.text("new_string").unwrap_or_default();
                let text = match self.effects.read(&path) {
                    Ok(text) => text,
                    Err(error) => return failed(error.to_string()),
                };
                let all = call
                    .input
                    .get("replace_all")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                match text.matches(old).count() {
                    0 => failed(format!(
                        "String to replace not found in file.\nString: {old}"
                    )),
                    count if count == 1 || all => {
                        match self.effects.write(&path, &text.replace(old, new)) {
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

/// A shell command's result text: what it printed, without trailing line breaks, stdout then
/// stderr; or the no-output text.
fn shell_text(run: &ShellRun) -> String {
    let trim = |text: &str| text.trim_end_matches(['\n', '\r']).to_owned();
    let parts: Vec<String> = [trim(&run.stdout), trim(&run.stderr)]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect();
    match parts.is_empty() {
        true => NO_OUTPUT.to_owned(),
        false => parts.join("\n"),
    }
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
/// `observe`, and sends the results with the next request. A call that needs approval is put to
/// `ask`. A call the user refuses, or one interrupted by `cancel`, gets the rejection, and the Turn
/// stops there without another request.
pub fn run_turn<E: Effects>(
    actions: &mut Actions<E>,
    messages: &[Message],
    send: &mut dyn FnMut(&[Message]) -> Result<Reply, TurnError>,
    ask: &mut dyn FnMut(&ToolUse, &Ask) -> Answer,
    observe: &mut dyn FnMut(Step<'_>),
    cancel: &Cancel,
) -> Result<Turn, TurnError> {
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
        added.extend(blocks.clone());
        if calls.is_empty() || !tool_use {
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
        let mut stopped = false;
        for call in &calls {
            let mut run = |actions: &mut Actions<E>, grant| {
                observe(Step::Running);
                actions.run(call, grant, cancel)
            };
            let (result, report) = match actions.check(call) {
                Check::Run(grant) => run(actions, grant),
                Check::Refuse(result, report) => (result, report),
                Check::Ask(why) => match ask(call, &why) {
                    Answer::Unanswerable => (
                        ToolResult::not_run(&call.id, unanswered_text(&call.name, &why)),
                        Report::Denied,
                    ),
                    Answer::Yes => run(actions, Grant::Rule(Source::Session)),
                    Answer::Always => match lasting_rule(&why) {
                        Some(rule) => {
                            actions.policy_mut().allow(rule, Source::Local);
                            run(actions, Grant::Rule(Source::Local))
                        }
                        None => run(actions, Grant::Rule(Source::Session)),
                    },
                    Answer::AcceptEdits => {
                        actions.set_mode(Mode::AcceptEdits);
                        run(actions, Grant::Mode)
                    }
                    Answer::No => (ToolResult::not_run(&call.id, REJECTED), Report::Rejected),
                },
            };
            if report == Report::Denied {
                denials.push(call.clone());
            }
            observe(Step::Answered(call, &result, &report));
            results.push(Content::ToolResult(result));
            if report == Report::Rejected {
                stopped = true;
                break;
            }
        }
        let message = Message::UserBlocks(results);
        added.push(message.clone());
        if stopped {
            return Ok(Turn {
                reply: total.expect("a reply"),
                messages: added,
                denials,
                stopped: true,
            });
        }
        wire.push(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::permission::Launch;
    use crate::domain::turn::{Timeline, Usage};
    use std::collections::HashMap;
    use std::time::Instant;

    /// Effects in memory: files, and a shell whose commands print nothing.
    #[derive(Default)]
    struct Memory {
        files: HashMap<PathBuf, String>,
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

        fn read(&mut self, path: &Path) -> io::Result<String> {
            self.files
                .get(path)
                .cloned()
                .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        }

        fn write(&mut self, path: &Path, content: &str) -> io::Result<()> {
            self.files.insert(path.to_path_buf(), content.to_owned());
            Ok(())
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
                &mut |_, why| {
                    assert_eq!(*why, Ask::Command("ping -n 1 127.0.0.1".into()));
                    answer
                },
                &mut |_| {},
                &Cancel::default(),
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
        assert_eq!(memory.files[&file], "beta\n");
    }
}
