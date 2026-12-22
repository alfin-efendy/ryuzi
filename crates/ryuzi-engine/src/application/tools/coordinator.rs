//! Coordinator mode (F12 R65): the main conversation hands work to workers. The comparator turns
//! it on with CLAUDE_CODE_COORDINATOR_MODE in a run that is not interactive, or in a remote
//! workspace, which Ryuzi has not (chunk-pm44h3fg.js, `qd`): so it is print mode's, and the shell
//! ignores RYUZI_COORDINATOR_MODE (fixtures/background/coordinator-120x40.json). What it changes
//! is recorded in fixtures/background/coordinator-print.json. The comparator's
//! CLAUDE_CODE_BASE_REF, CLAUDE_CODE_BASE_REFS, CLAUDE_CODE_REPO_CHECKOUTS and
//! CLAUDE_STAGE_FILE_ROOT change nothing there, so Ryuzi reads no variable of those names. The
//! words sent to the Model are Ryuzi's own (ADR 0025, ADR 0079).

use super::ToolSpec;
use crate::domain::session::Entrypoint;
use regex::Regex;
use std::sync::{LazyLock, OnceLock};

/// The tools the coordinator keeps (chunk-w4nt9t9s.js, `Lts`), restricted to Ryuzi's.
const KEPT: [&str; 7] = [
    "Agent",
    "ListAgents",
    "SendMessage",
    "Skill",
    "StructuredOutput",
    "TaskStop",
    "Workflow",
];

/// The tools the reminder names, each with what it does: a fixed list, whatever the Session's
/// rules take away (chunk-qtedghmz.js, `MMc`; fixtures/background/coordinator-print.json,
/// coord-skill-noskill), restricted to those Ryuzi's workers have. Monitor is not one of them
/// (ADR 0092).
const WORKERS_TOOLS: [(&str, &str); 15] = [
    ("Agent", "start a sub-agent of its own"),
    ("Bash", "run shell commands"),
    ("Edit", "change the text of a file"),
    ("EnterWorktree", "make a git worktree and work in it"),
    ("ExitWorktree", "leave that worktree"),
    ("Glob", "find files by their names"),
    ("Grep", "search the text of files"),
    ("NotebookEdit", "change the cells of a Jupyter notebook"),
    ("Read", "read a file"),
    ("Skill", "load a skill and carry it out"),
    ("TaskStop", "stop a background task"),
    ("ToolSearch", "load the schema of a deferred tool"),
    ("WebFetch", "read a web page"),
    ("WebSearch", "search the web"),
    ("Write", "create or replace a file"),
];

/// What RYUZI_COORDINATOR_SKILL_GUIDANCE adds to the reminder while the coordinator has Skill.
const SKILL_GUIDANCE: &str = "Before you brief a worker on work that a listed skill covers, or \
answer about that work, load the skill with your Skill tool, so that your brief and your answer \
follow it. Your load only reads its instructions and runs nothing: only workers carry a skill \
out, so put \"Use the /<name> skill\" in the worker's prompt.";

/// What a shell command of a skill's instructions gives way to when the coordinator loads them.
const NOT_RUN: &str = "[command not run: the coordinator only reads a skill; a worker runs it]";

/// What `/batch`, which only the user starts, sends in coordinator mode in place of its
/// instructions (fixtures/background/coordinator-print.json, coord-batch-slash).
pub const BATCH_UNAVAILABLE: &str = "/batch can be started by the user alone, and it cannot run \
in coordinator mode: its instructions are not loaded here, and a worker cannot start it with the \
Skill tool, so do not ask one to.
Description: Plan a large change and have agents carry it out in parallel.

Tell the user that /batch is not available in coordinator mode. Only if workers can do the work \
itself with their own tools may you brief one to do it directly; do not promise that otherwise.";

/// Coordinator mode as the environment switches it on, with what its variables set.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Coordinator {
    /// RYUZI_COORDINATOR_EXTRA_TOOLS: the tools the coordinator is offered besides, by name.
    extra: Vec<String>,
    /// RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL: an Agent call's `model` is dropped. The
    /// agent type's Model and the sub-agent variables still apply (chunk-g998fret.js).
    pub inherit_model: bool,
    /// RYUZI_COORDINATOR_SKILL_GUIDANCE.
    skill_guidance: bool,
}

impl Coordinator {
    /// Coordinator mode as the variables `var` give it to a Session of `entrypoint`: none unless
    /// RYUZI_COORDINATOR_MODE is set in print mode.
    pub fn from_env(
        var: impl Fn(&str) -> Option<String>,
        entrypoint: Entrypoint,
    ) -> Option<Coordinator> {
        let truthy = |name: &str| {
            var(name).is_some_and(|value| {
                let value = value.trim().to_ascii_lowercase();
                matches!(value.as_str(), "1" | "true" | "yes" | "on")
            })
        };
        if entrypoint != Entrypoint::Print || !truthy("RYUZI_COORDINATOR_MODE") {
            return None;
        }
        let extra = var("RYUZI_COORDINATOR_EXTRA_TOOLS").unwrap_or_default();
        Some(Coordinator {
            extra: (extra.split(','))
                .map(|name| name.trim().to_owned())
                .filter(|name| !name.is_empty())
                .collect(),
            inherit_model: truthy("RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL"),
            skill_guidance: truthy("RYUZI_COORDINATOR_SKILL_GUIDANCE"),
        })
    }

    /// Whether the coordinator keeps the tool `name`.
    pub(super) fn keeps(&self, name: &str) -> bool {
        KEPT.contains(&name) || self.extra.iter().any(|extra| extra == name)
    }

    /// The text of the reminder that tells the coordinator what a worker can use: Agent only
    /// where a worker may start sub-agents (`nested`), and with `skill` offered to the
    /// coordinator the guidance its variable asks for. Ryuzi's sub-agents are offered no
    /// server tool, so it names no server.
    pub(super) fn reminder(&self, nested: bool, skill: bool) -> String {
        let mut text = "# workerToolsContext\nA worker that you start with the Agent tool can use \
                        these tools:"
            .to_owned();
        for (name, does) in WORKERS_TOOLS {
            if nested || name != "Agent" {
                text.push_str(&format!("\n- {name}: {does}"));
            }
        }
        if self.skill_guidance && skill {
            text.push_str("\n\n");
            text.push_str(SKILL_GUIDANCE);
        }
        text.push_str(
            "\n\nRyuzi added this on its own as background for you: report it only when the user \
             asks or the request needs it.",
        );
        text
    }
}

/// What coordinator mode adds to the Skill tool's description, for the coordinator and its
/// workers alike.
const SKILL_NOTE: &str = " In coordinator mode, the coordinator's own call only reads: it gets the skill's instructions and runs nothing, neither a shell command nor the tools the skill declares, so it hands the work to a worker or, when the skill divides the work among agents, starts those workers itself and puts their answers together. A worker's call carries the skill out as usual.";

/// The Skill tool `spec` as coordinator mode offers it. Its description is made once.
pub(super) fn skill_spec(spec: ToolSpec) -> ToolSpec {
    static DESCRIPTION: OnceLock<&str> = OnceLock::new();
    let description = DESCRIPTION
        .get_or_init(|| Box::leak(format!("{}{SKILL_NOTE}", spec.description).into_boxed_str()));
    ToolSpec {
        description,
        ..spec
    }
}

/// Whether `name` is a tool the reminder says a worker can use.
pub(super) fn is_workers(name: &str) -> bool {
    WORKERS_TOOLS.iter().any(|(tool, _)| *tool == name)
}

/// The refusal of the coordinator's call of `name`, a tool its workers have.
pub(super) fn refused(name: &str) -> String {
    format!(
        "<tool_use_error>Error: No such tool available: {name}. The coordinator does not have \
         {name}: start a worker with the Agent tool to run it.</tool_use_error>"
    )
}

/// The result of the coordinator's Skill call of `name`, which only read it.
pub(super) fn loaded(name: &str) -> String {
    format!(
        "Loaded the instructions of skill {name} to read only. Nothing was run: give the work to \
         a worker."
    )
}

/// A skill's instructions `body` as the coordinator reads them: each shell command they would
/// have run gives way to a note that it was not run.
pub(super) fn read_only(body: &str) -> String {
    static COMMAND: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?m)```!\s*\n?[\s\S]*?\n?```|(^|\s)!`[^`]+`").expect("valid command pattern")
    });
    COMMAND
        .replace_all(body, format!("${{1}}{NOT_RUN}"))
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(entrypoint: Entrypoint, vars: &[(&str, &str)]) -> Option<Coordinator> {
        Coordinator::from_env(
            |name| {
                let found = vars.iter().find(|(known, _)| *known == name);
                found.map(|(_, value)| (*value).to_owned())
            },
            entrypoint,
        )
    }

    #[test]
    fn only_print_mode_takes_coordinator_mode_from_a_truthy_value() {
        for value in ["1", "true", " Yes ", "ON"] {
            let vars = [("RYUZI_COORDINATOR_MODE", value)];
            assert!(read(Entrypoint::Print, &vars).is_some(), "{value}");
            assert!(read(Entrypoint::Shell, &vars).is_none(), "{value}");
        }
        for value in ["0", "false", "", "2"] {
            let vars = [("RYUZI_COORDINATOR_MODE", value)];
            assert!(read(Entrypoint::Print, &vars).is_none(), "{value}");
        }
        assert!(read(Entrypoint::Print, &[]).is_none());
    }

    #[test]
    fn the_extra_names_are_trimmed_and_empty_ones_dropped() {
        let vars = [
            ("RYUZI_COORDINATOR_MODE", "1"),
            ("RYUZI_COORDINATOR_EXTRA_TOOLS", " Read, ,Bash,"),
        ];
        let coordinator = read(Entrypoint::Print, &vars).unwrap();
        for name in ["Read", "Bash", "Agent", "Workflow"] {
            assert!(coordinator.keeps(name), "{name}");
        }
        for name in ["", " Read", "Edit", "read"] {
            assert!(!coordinator.keeps(name), "{name:?}");
        }
    }

    #[test]
    fn a_read_only_skill_keeps_its_words_and_runs_no_command() {
        let body = "Before\n!`git status`\nMiddle !`ls` end\n```!\nrm x\n```\nAfter a!`b`";
        let read = read_only(body);
        assert_eq!(
            read,
            format!("Before\n{NOT_RUN}\nMiddle {NOT_RUN} end\n{NOT_RUN}\nAfter a!`b`")
        );
    }
}
