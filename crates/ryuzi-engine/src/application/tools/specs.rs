//! The tools Ryuzi offers, as the request names them (ADR 0025): each tool's name, input schema
//! and description, a call's input as its schema orders it and as the history keeps it, and the
//! results a refused, cancelled or unanswered call gets.
use super::{
    agent, bash, cron, messaging, monitor, plan, question, tasks, tool_search, wakeup, workflow,
    worktree,
};
use crate::domain::action::ToolUse;
use serde_json::{Map, Value};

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
pub const TOOLS: [ToolSpec; 30] = [
    ToolSpec {
        name: "Bash",
        description: "Runs a shell command in the workspace with Git Bash and returns what it \
                      printed. Describe what the command does in a few words. Do not read, \
                      search or edit files through it with cat, head, tail, sed, awk, find, grep \
                      or echo: Read, Edit, Write, Glob and Grep do that.",
        schema: r#"{"type":"object","properties":{"command":{"type":"string","description":"The command to run"},"description":{"type":"string","description":"What the command does, in a few words"},"timeout":{"type":"number","description":"How long the command may run, in milliseconds; at most 600000. In print mode, with run_in_background, how long it may run in the background: 600000 when left out, at most 7200000; at that limit it is stopped and its notification says so"},"run_in_background":{"type":"boolean","description":"Run the command in the background: the result comes at once, and a notification when it ends"}},"required":["command"],"additionalProperties":false}"#,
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
                      source, insert a cell after it, or remove it.",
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
    worktree::ENTER,
    worktree::EXIT,
    cron::CREATE,
    cron::DELETE,
    cron::LIST,
    wakeup::SPEC,
    messaging::LIST,
    messaging::SEND,
    workflow::SPEC,
];

/// Bash while RYUZI_DISABLE_BACKGROUND_TASKS is set: the comparator offers it without
/// run_in_background, and nothing in its descriptions names it
/// (fixtures/background/bg-switch-disable-print.json, disable; agent-switches-120x40.json,
/// offer-disable).
pub const BASH_FOREGROUND: ToolSpec = ToolSpec {
    schema: r#"{"type":"object","properties":{"command":{"type":"string","description":"The command to run"},"timeout":{"type":"number","description":"How long the command may run, in milliseconds; at most 600000"},"description":{"type":"string","description":"What the command does, in a few words"}},"required":["command"],"additionalProperties":false}"#,
    ..TOOLS[0]
};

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
/// denial records take it conformed ([`super::run_with_hooks`]).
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
pub(super) const DECLINED: &str =
    "The user doesn't want to proceed with this tool use. The tool use was \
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
/// Ryuzi's own guidance after the dontAsk denial's first sentence (ADR 0025: prose sent to the
/// Provider is Ryuzi's own, to the same contract).
pub(super) const DONT_ASK_GUIDANCE: &str =
    "You may try other tools that fit the task in an ordinary way, \
                                 but do not try to get around this denial. If the task cannot be \
                                 done without this action, stop and tell the user what you were \
                                 trying to do and why it needs this permission, and let them \
                                 decide.";

#[cfg(test)]
mod tests {
    use super::super::tests::call;
    use super::*;

    /// The Bash description keeps its first sentence and sends file reads, searches and edits to
    /// the file tools, naming the commands it is not for, as the comparator's Bash description
    /// does (chunk-apeq4vjx.js). Compared by its facts (ADR 0079); dogfood finding 2026-12-22
    /// 22:05: the Model read and edited files through Bash.
    #[test]
    fn the_bash_description_sends_file_work_to_the_file_tools() {
        let bash = TOOLS.iter().find(|tool| tool.name == "Bash").unwrap();
        assert!(bash.description.starts_with(
            "Runs a shell command in the workspace with Git Bash and returns what it printed."
        ));
        for named in [
            "cat", "head", "tail", "sed", "awk", "find", "grep", "echo", "Read", "Edit", "Write",
            "Glob", "Grep",
        ] {
            assert!(bash.description.contains(named), "{named}");
        }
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
}
