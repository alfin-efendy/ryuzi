//! How an agent() call narrows its agent (F12 R66; ticket 49): the type `agentType` names, the
//! tools `disallowedTools` takes away and the Bash rules of `bashCommandClamp`. A malformed list
//! or rule starts no agent and counts none (chunk-dy1shxyf.js `vs`;
//! fixtures/background/workflow-agent-types-print.json, options-bad). The first sentence of each
//! refusal follows the recording; what explains it is Ryuzi's own (ADR 0025 as amended by
//! ADR 0079).

use serde_json::Value;

use crate::domain::permission::{parsed_entry, BadClampEntry, Clamp};

/// Why a clamped call whose agent would have no Bash starts none.
pub const BINDS_NOTHING: &str = "agent() opts.bashCommandClamp can bind nothing: the spawned \
    agent's resolved tool pool has no Bash (removed by this spawn's disallowedTools, the agent \
    definition's denies, or absent from the session pool). There is no command for the clamp to \
    restrict, and the agent would work without the commands the call meant to leave it: drop the \
    clamp, or leave the agent Bash.";

/// What a call narrows its agent by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Narrowing {
    /// The agent type the call names, as text.
    pub agent_type: Option<String>,
    /// The tools the call takes from the agent, as tool names or rules, each once, in order.
    pub disallowed: Vec<String>,
    /// The rules the agent's commands must match.
    pub clamp: Option<Clamp>,
}

impl Narrowing {
    /// The narrowing the call's `options` ask for, or why the call is refused. An empty list
    /// narrows nothing.
    pub fn of(options: Option<&Value>) -> Result<Narrowing, String> {
        let member = |name| options.and_then(|options| options.get(name));
        let mut disallowed = match member("disallowedTools") {
            None => Vec::new(),
            Some(value) => entries(value).map_err(|got| {
                format!(
                    "agent() opts.disallowedTools must be an array of non-empty tool-name \
                     strings (e.g. ['Bash', 'Write']); got {got}. The agent was not started, so \
                     that it never has more tools than the call leaves it."
                )
            })?,
        };
        disallowed.sort();
        disallowed.dedup();
        let clamped = match member("bashCommandClamp") {
            None => Vec::new(),
            Some(value) => entries(value).map_err(|got| {
                format!(
                    "agent() opts.bashCommandClamp must be an array of non-empty strings; got \
                     {got}. The agent was not started, so that it never runs without the clamp \
                     the call asks for."
                )
            })?,
        };
        let clamp = match clamped.is_empty() {
            true => None,
            false => Some(Clamp::parse(clamped).map_err(inert)?),
        };
        let agent_type = match member("agentType") {
            None | Some(Value::Null) => None,
            Some(Value::String(name)) => Some(name.clone()),
            Some(other) => Some(other.to_string()),
        };
        Ok(Narrowing {
            agent_type,
            disallowed,
            clamp,
        })
    }

    /// Why the call is refused for the first entry of disallowedTools that names none of the
    /// Session's tools, `names`, and as it is written can take none away: another case of a tool's
    /// name, a name no tool can have, or a wildcard where none is read. The agent would have a
    /// tool its call means to take away. A name no tool has in any case takes nothing and stands
    /// (chunk-dy1shxyf.js `Pn`; read from source, not recorded). A server's name in another case
    /// stands too, as no workflow agent has a server's tools here.
    pub fn check(&self, names: &[&str]) -> Result<(), String> {
        for entry in &self.disallowed {
            let (tool, _) = parsed_entry(entry);
            if names.contains(&tool) {
                continue;
            }
            if let Some(fault) = fault(entry, tool, names) {
                return Err(format!(
                    "agent() opts.disallowedTools entry '{entry}' {fault} The agent was not \
                     started, so that it never has more tools than the call leaves it."
                ));
            }
        }
        Ok(())
    }
}

/// What keeps `entry`, which parses to the name `tool`, from taking away any of the tools
/// `names`, if it was meant to: the first sentence as the comparator's source has it, then what
/// to write instead.
fn fault(entry: &str, tool: &str, names: &[&str]) -> Option<String> {
    if tool.contains(|c: char| c.is_whitespace() || matches!(c, '\u{feff}' | '(' | ')')) {
        return Some(format!(
            "parses to tool name '{tool}', which can never match a tool. Write the name directly \
             before its parentheses, and close them."
        ));
    }
    let server = (tool.get(..5)).is_some_and(|head| head.eq_ignore_ascii_case("mcp__"));
    if server {
        let (server, tool) = match tool[5..].split_once("__") {
            Some((server, tool)) => (server, Some(tool)),
            None => (&tool[5..], None),
        };
        let pattern = |name: &str| name.contains('*') && name != "*";
        return if server.is_empty() {
            Some(
                "cannot match any tool \u{2014} its server segment is empty, so it names no \
                 server. Write 'mcp__<server>' for one server's tools, or 'mcp__*' for all of \
                 them."
                    .to_owned(),
            )
        } else if pattern(server) {
            Some(
                "cannot match any tool \u{2014} server names take no wildcard. Write a server's \
                 whole name, or 'mcp__*' for the tools of every server."
                    .to_owned(),
            )
        } else if tool.is_some_and(pattern) {
            Some(
                "cannot match any tool \u{2014} tool names take no wildcard. Write each tool's \
                 whole name, or 'mcp__<server>' for all of a server's tools."
                    .to_owned(),
            )
        } else {
            None
        };
    }
    if tool.contains('*') {
        return Some(
            "cannot match any tool \u{2014} '*' is not a deny wildcard outside mcp__ server \
             specs. Write the name of each tool to take away."
                .to_owned(),
        );
    }
    // Skill stands also where the Session has no skills.
    if tool == "Skill" {
        return None;
    }
    let meant = (names.iter().copied())
        .chain(["Skill"])
        .find(|name| name.eq_ignore_ascii_case(tool))?;
    let read = match tool == entry {
        true => String::new(),
        false => format!("(parsed tool name '{tool}') "),
    };
    Some(format!(
        "{read}does not match any tool, but '{meant}' exists \u{2014} tool names are \
         case-sensitive. Write '{meant}'."
    ))
}

/// A list option's entries: strings that are not empty and have no blank at either end. Otherwise
/// what was given, as the refusal names it.
fn entries(value: &Value) -> Result<Vec<String>, &'static str> {
    let items = match value {
        Value::Array(items) => items,
        Value::String(_) => return Err("string"),
        Value::Number(_) => return Err("number"),
        Value::Bool(_) => return Err("boolean"),
        Value::Null | Value::Object(_) => return Err("object"),
    };
    let entry = |item: &Value| {
        let text = item.as_str()?;
        (!text.is_empty() && text == trimmed(text)).then(|| text.to_owned())
    };
    (items.iter().map(entry).collect::<Option<Vec<_>>>())
        .ok_or("an array with non-string, empty, or whitespace-padded entries")
}

/// `text` without the blanks at its ends, as the script's own `trim` takes them.
fn trimmed(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// The refusal of a clamp entry that is no Bash rule.
fn inert(bad: BadClampEntry) -> String {
    let fault = match bad.content.as_deref() {
        None | Some("") => " with no rule content",
        Some(content) if content != trimmed(content) => " with whitespace-padded rule content",
        Some(_) => "",
    };
    format!(
        "agent() opts.bashCommandClamp entry '{}' must be a 'Bash(<command or prefix>)' \
         permission rule (tool name case-sensitive, non-empty content with no leading/trailing \
         whitespace inside the parens); it parses to tool '{}'{fault}. An entry of another form \
         would admit no command, so the agent was not started.",
        bad.entry, bad.tool
    )
}
