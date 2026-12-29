//! The agent types the Session's rules take away: from the lists of types, from the Agent tool
//! and from a workflow script's agent() (F12 R66; ticket 49; chunk-apeq4vjx.js `FQs`;
//! fixtures/background/workflow-agent-types-print.json, denied-types, denied-flag,
//! builtin-denied and agentCases).

use super::{tool_name, Kind, Tools};
use crate::domain::permission::{self, Policy, Source};

/// How the rules take a type away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Denied {
    /// A deny rule `Agent(<type>)` of this source names it.
    Rule(Source),
    /// It is a built-in type with a list of tools, each of them denied (chunk-apeq4vjx.js `pmt`
    /// and `$4`; builtin-denied and agent-tools).
    Tools,
}

/// The source of the deny rule that names the type `name`, under the Agent tool's name or its
/// older one (chunk-gdphycvw.js `rue`).
pub(super) fn rule(policy: &Policy, name: &str) -> Option<Source> {
    (policy.rules(permission::Kind::Deny).iter())
        .filter(|(rule, _)| matches!(rule.tool.as_str(), "Agent" | "Task"))
        .find(|(rule, _)| rule.content.as_deref() == Some(name))
        .map(|(_, source)| *source)
}

/// Whether and how the rules of `policy` take away the type `kind`, whose name is `name`.
pub(super) fn denied(policy: &Policy, name: &str, kind: &Kind) -> Option<Denied> {
    if let Some(source) = rule(policy, name) {
        return Some(Denied::Rule(source));
    }
    let Kind::BuiltIn(built_in) = kind else {
        return None;
    };
    let Tools::Only(tools) = built_in.agent()?.tools else {
        return None;
    };
    (tools.iter())
        .all(|tool| policy.disables(tool_name(tool), None))
        .then_some(Denied::Tools)
}

/// How a refusal names the source of a rule.
pub(super) fn settings_name(source: Source) -> &'static str {
    match source {
        Source::CliArg => "cliArg",
        Source::User => "userSettings",
        Source::Project => "projectSettings",
        Source::Local => "localSettings",
        Source::Session => "session",
        Source::Command => "command",
    }
}

/// Why a type whose listed tools are all denied starts no agent (chunk-apeq4vjx.js `xon`).
pub(super) fn without_tools(name: &str) -> String {
    format!(
        "Agent type '{name}' is unavailable because every tool it may use is denied by the \
         current permission settings."
    )
}

/// Why the Agent tool starts no sub-agent of the type `name` that a deny rule of `source` names
/// (chunk-g998fret.js `dn`; agent-denied).
pub(super) fn by_rule(name: &str, source: Source) -> String {
    format!(
        "Agent type '{name}' has been denied by permission rule 'Agent({name})' from {}.",
        settings_name(source)
    )
}
