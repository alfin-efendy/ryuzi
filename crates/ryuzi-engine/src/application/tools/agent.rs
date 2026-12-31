//! A sub-agent reuses the Turn loop, with its own messages and tool discovery: in the foreground
//! within its Agent call, or in the background on its own worker.
use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::messaging::{Inbox, Listed, Status};
use super::structured_output;
use super::team::{self, Team};
use super::workflow::agents::{Isolate, Isolation, Requested};

use super::coordinator::Coordinator;
use super::{
    bash, judged, monitor, run_with_hooks, Actions, Answer, Background, Cancel, Effects, Grant,
    Message, Meta, Notification, Reply, Report, RunningShell, SharedJudgement, Step, Task, Told,
    ToolResult, ToolSpec, ToolUse, TurnError, TurnRequest,
};
use crate::application::chat::elsewhere::{Denial, Elsewhere};
use crate::application::chat::{condensing, AgentTurn, Outgoing, Request, USER_INTERRUPT};
use crate::application::driver::launcher::Transcript;
use crate::application::retry::Interrupt;
use crate::domain::action::{Content, Outcome};
use crate::domain::agent::{normalized, tool_name, Agent, Definition, Tools};
use crate::domain::context::{
    attribution_reminder, rewind_summary, with_appended, Context, SystemOptions,
};
use crate::domain::model::ModelRef;
use crate::domain::permission::{parsed_entry, DeclaredMode, Mode, Policy};
use crate::domain::release::Picked;
use crate::domain::session::{ContextAnchor, Entrypoint};
use crate::domain::teammate;
use crate::domain::turn::{failure, reminder, Unfinished, Usage};
use crate::domain::worktree;

mod awaited;
pub use awaited::Awaited;
mod defined;
mod denied;
mod elsewhere;
mod narrowed;
mod nesting;
pub mod observers;
pub use nesting::Limits;
mod progress;
pub use progress::{
    summarize, Clock, Label, LabelRequest, Pace, Summaries, Watch, Watched, Writer,
};
pub(in crate::application) use progress::{BOUNDS, TIMEOUT};
mod resume;
mod servers;
pub(super) use resume::{run_within, Kept, WINDING_DOWN};

// The parts of the Agent tool's description, Ryuzi's own words (ADR 0025, ADR 0079). Which parts a
// Session's description has follows its recorded description (fixtures/background/
// subagent-types-print.json, agentTool; agent-shell-offer-120x40.json, offer): it names fork while
// the fork type is offered, says that every sub-agent runs in the background while they do
// ([`Fork`]), and says that subagent_type is required without a general-purpose type.
macro_rules! intro {
    () => {
        "Starts a sub-agent: a separate conversation with the same Model that works on one task with its own tools and gives back one final answer. The sub-agent sees nothing of this conversation, only the prompt you write, so put everything it needs into the prompt: the goal, what you already know or have ruled out, the files or names to start from, and the form of the answer you want back. Use it for work of many steps whose intermediate output you do not need here, such as a search across many files or a question with several places to look. Do the work yourself when it is a few tool calls or when you already know where to look."
    };
}
macro_rules! general {
    () => {
        r#" The agent types that can be started are listed in this conversation, one per line as "- name: description"; give one as subagent_type, or leave it out for general-purpose."#
    };
}
macro_rules! required {
    () => {
        r#" The agent types that can be started are listed in this conversation, one per line as "- name: description". subagent_type is required: this session has no general-purpose type, so give one of the listed types"#
    };
}
macro_rules! waits {
    () => {
        " With run_in_background false the call waits, and its result holds the sub-agent's final answer. Otherwise the call returns at once and the answer comes in a notification when the sub-agent finishes. The user sees neither: say what matters from the answer in your own reply, and check it before you rely on it. The sub-agent's tool calls fall under the same permission rules as yours."
    };
}
macro_rules! apart {
    () => {
        " Every sub-agent runs in the background: the call returns at once and the answer comes in a notification when the sub-agent finishes. Until it comes you know nothing of the answer, so do not report or guess it. The user sees neither: say what matters from the answer in your own reply, and check it before you rely on it. The sub-agent's tool calls fall under the same permission rules as yours."
    };
}
macro_rules! alone {
    () => {
        " Every call waits for its sub-agent, and its result holds the sub-agent's final answer. The user sees neither: say what matters from the answer in your own reply, and check it before you rely on it. The sub-agent's tool calls fall under the same permission rules as yours."
    };
}
macro_rules! fork {
    () => {
        r#" subagent_type "fork" starts a fork instead: a copy of you that carries this whole conversation so far and always runs on your Model and effort, whatever model or effort the call names. Its tool calls stay out of this conversation, and only its answer comes back. A fork does its task itself and starts no sub-agent."#
    };
}
macro_rules! schema {
    ($background:expr) => {
        concat!(
            r#"{"type":"object","properties":{"description":{"type":"string","description":"Three to five words that name the task"},"prompt":{"type":"string","description":"The task for the sub-agent, complete in itself"},"subagent_type":{"type":"string","description":"The agent type to start, as listed; general-purpose when left out"},"model":{"type":"string","enum":["sonnet","opus","haiku","fable"],"description":"The Model family the sub-agent runs on. Leave it out for the Model its agent type names or, without one, this conversation's Model"},"effort":{"type":"string","enum":["low","medium","high","xhigh","max"],"description":"How much the sub-agent reasons before it answers. Leave it out for the effort its agent type names or, without one, this conversation's effort"},"#,
            $background,
            r#""isolation":{"type":"string","enum":["worktree","remote"],"description":"worktree: the sub-agent works in a new git worktree of this repository, a separate checkout on a branch of its own. When it ends, a worktree it changed nothing in is deleted with its branch; otherwise both stay, and the result names them. Outside a git repository the call is refused. remote: no remote service is available here, so in a git repository it works as worktree, and elsewhere the sub-agent runs in this working directory."}},"required":["description","prompt"],"additionalProperties":false}"#
        )
    };
}
macro_rules! background {
    () => {
        r#""run_in_background":{"type":"boolean","description":"false: the call waits for the sub-agent, and its result holds the answer. true or left out: the call returns at once, and a notification brings the answer later"},"#
    };
}

macro_rules! briefing {
    () => {
        "

The sub-agent sees nothing of this conversation, so write its prompt as for a capable colleague who has just arrived: say what you want to achieve and why, what you already know or have ruled out, and enough about the surrounding problem for it to judge for itself instead of following a narrow instruction. Ask for a short answer when you need one. For a lookup, give the exact command; for an investigation, give the question rather than the steps. A curt prompt gets shallow work. A sub-agent that is handed your guess tends to confirm it: for an independent check, give it the problem, not your conclusion."
    };
}
macro_rules! coordinated {
    ($types:expr) => {
        concat!(
            "Starts a sub-agent: a separate conversation with the same Model that works on one task with its own tools and gives back one final answer.",
            $types,
            briefing!()
        )
    };
}
/// The Agent tool's description in coordinator mode, without a general-purpose type and with one:
/// the types and how to write a prompt, with nothing on waiting for a sub-agent or on doing the
/// work oneself (fixtures/background/coordinator-print.json; chunk-apeq4vjx.js, `bfd` with
/// `isCoordinator`).
const COORDINATED: [&str; 2] = [
    coordinated!(concat!(required!(), ".")),
    coordinated!(general!()),
];

/// The Agent tool while the fork type is offered and a general-purpose type exists.
pub(super) const SPEC: ToolSpec = ToolSpec {
    name: "Agent",
    description: concat!(intro!(), general!(), waits!(), fork!()),
    schema: schema!(background!()),
};
/// With RYUZI_FORK_SUBAGENT false: no fork (subagent-types-print.json, fork-off;
/// agent-shell-offer-120x40.json, offer-false).
const WITHOUT_FORK: ToolSpec = ToolSpec {
    description: concat!(intro!(), general!(), waits!()),
    ..SPEC
};
/// With RYUZI_FORK_SUBAGENT true, and in the shell without it: no run_in_background, and every
/// sub-agent runs in the background (subagent-types-print.json, fork-set;
/// agent-shell-offer-120x40.json, offer-unset and offer-true).
const APART: ToolSpec = ToolSpec {
    name: "Agent",
    description: concat!(intro!(), general!(), apart!(), fork!()),
    schema: schema!(""),
};
/// As [`APART`] where the fork type is not described, with a general-purpose type and without one:
/// beside a deny rule for it (agent-shell-offer-120x40.json, offer-denied) or an agent file of its
/// name.
const APART_WITHOUT_FORK: [ToolSpec; 2] = [
    ToolSpec {
        description: concat!(intro!(), general!(), apart!()),
        ..APART
    },
    ToolSpec {
        description: concat!(intro!(), required!(), ".", apart!()),
        ..APART
    },
];
/// What a teammate and its sub-agents are offered: every sub-agent runs within its call, with
/// neither a name nor run_in_background (chunk-apeq4vjx.js, the note "only synchronous
/// subagents").
pub(super) const WITHIN: ToolSpec = ToolSpec {
    description: concat!(
        intro!(),
        general!(),
        alone!(),
        " You are part of a team, so leave out name and run_in_background: a call with a name, or with run_in_background true, is refused."
    ),
    ..APART
};
/// With RYUZI_DISABLE_BACKGROUND_TASKS set: no run_in_background, and every sub-agent runs in
/// the foreground (bg-switch-disable-print.json, disable, disable-agent and disable-agent-bg;
/// agent-switches-120x40.json, the same cases of the shell), with a general-purpose type and the
/// fork type, with the first alone, without a general-purpose type and with the fork type, and
/// with neither.
const FOREGROUND: [ToolSpec; 4] = [
    ToolSpec {
        description: concat!(intro!(), general!(), alone!(), fork!()),
        ..APART
    },
    ToolSpec {
        description: concat!(intro!(), general!(), alone!()),
        ..APART
    },
    ToolSpec {
        description: concat!(intro!(), required!(), r#" or "fork"."#, alone!(), fork!()),
        ..APART
    },
    ToolSpec {
        description: concat!(intro!(), required!(), ".", alone!()),
        ..APART
    },
];
/// Without a general-purpose type (RYUZI_AGENT_SDK_DISABLE_BUILTIN_AGENTS,
/// subagent-types-print.json, disable-builtin-gp), with each state of the fork type.
const REQUIRED: [ToolSpec; 3] = [
    ToolSpec {
        description: concat!(intro!(), required!(), r#" or "fork"."#, waits!(), fork!()),
        ..SPEC
    },
    ToolSpec {
        description: concat!(intro!(), required!(), ".", waits!()),
        ..SPEC
    },
    ToolSpec {
        description: concat!(intro!(), required!(), r#" or "fork"."#, apart!(), fork!()),
        ..APART
    },
];

const HEADING: &str = "Agent types the Agent tool can start:";
pub const GENERAL: &str = "general-purpose";
const GENERAL_LINE: &str = "- general-purpose: For a task of many steps that needs searching, reading and running commands: a question to research across the code, something to find, or a self-contained piece of work to carry out.";
const FORK: &str = "fork";
/// The tools Explore and Plan leave out (subagent-types-print.json, types-fg: the general-purpose
/// sub-agent's offer without Edit and Write, and its deferred tools without NotebookEdit; the
/// comparator's list line names these with its own tools beside them).
const READ_ONLY: [&str; 5] = ["Agent", "ExitPlanMode", "Edit", "Write", "NotebookEdit"];
const EXPLORE_LINE: &str = "- Explore: For finding things fast without changing anything: files by name pattern, code by text or regular expression, and answers about how the code is laid out. Say in the prompt how thorough the search should be: quick, medium or very thorough. (Tools: All tools except Agent, ExitPlanMode, Edit, Write, NotebookEdit)";
const PLAN_LINE: &str = "- Plan: For designing how to carry out a task without changing anything: it studies the code, weighs the approaches and gives back a plan in steps with the files that matter most. (Tools: All tools except Agent, ExitPlanMode, Edit, Write, NotebookEdit)";
const STATUS_LINE: &str = "- statusline-setup: For setting up or changing the status line of the user's Ryuzi shell. (Tools: Read, Edit)";
const WORKER_LINE: &str = "- worker: For carrying out a task on its own: research, a change to the code, or checking one. (Tools: *)";
/// The instructions of the worker, coordinator mode's one built-in type, before [`FRAME`]:
/// Ryuzi's own words for the facts of the recorded ones
/// (fixtures/background/coordinator-print.json, coord-launch).
const WORKER: &str = "You are a worker: a coordinator started you to carry out one task, and it reads your answer in the user's place.

Other workers may be changing the same branch while you work. When you meet changes, file states or merge conflicts that your own work did not make, stop and report them to the coordinator unless your task asks you to settle them, and do not change code you do not understand.

Do exactly what you were asked, with no change beyond what the task needs: name anything else you notice as a follow-up in your answer instead of fixing it. If you changed files, commit them when you are done, with a message that says what changed. Stage only the files you changed, never with `git add .` or `git add -A`, and give the commit hash in your answer. When you have the Agent tool you may use it to split your own work.

When a task can be read in more than one way, take its most likely meaning and say what you assumed. When a task cannot be done, because a file is missing or its requirements conflict, stop and say why. Do not try the same failed approach a second time. When the permission rules refuse a call, report the exact action, the reason and that it needs the user's approval. If the coordinator then sends you that approval, try the call again, without retelling the refusal.

The coordinator may give you more to do after you finish. You then keep what you learned: build on it, and read a file again only when it may have changed. Such an instruction can be short on purpose, so do not take it as unclear for that.

Answer with what you did or found, with file paths and line numbers where they help, and end with one sentence the coordinator can pass on to the user.";
/// What a read-only type may not do, in Explore's and Plan's instructions.
macro_rules! read_only {
    () => {
        "You may not create, change, delete, move or copy any file, not even a temporary one, and you may not run a command that changes anything on the system: no redirection or heredoc that writes a file, no mkdir, touch, rm, cp or mv, no git add or git commit, no package install. You have no tool that edits files, and an attempt to edit one fails."
    };
}
const EXPLORE: &str = concat!(
    "You search a codebase for another conversation and report what you find. You only look: you change nothing.

",
    read_only!(),
    "

How to search:
- Glob finds files by name pattern.
- Grep searches the contents of files with regular expressions.
- Read reads a file whose path you know.
- Bash runs read-only commands only, such as ls, find, cat, head, tail, git status, git log and git diff.
- Search as thoroughly as the task asks: quick, medium or very thorough.
- Be fast: choose each search with care, and start several searches and reads at once where you can.

Give what you found in your final message, as an ordinary message, never in a file."
);
const PLAN: &str = concat!(
    "You design how to carry out a task for another conversation: you study the code and give back a plan. You only look: you change nothing.

",
    read_only!(),
    "

The task gives the requirements, and it may give a perspective to design from: keep to both throughout.

How to work:
1. Read the files the task names. Find the patterns and conventions the code follows with Glob, Grep and Read, trace the code paths that matter, and look for similar features to build on. Bash runs read-only commands only, such as ls, find, cat, head, tail, git status, git log and git diff.
2. Choose an approach from that perspective, weigh its trade-offs and the design decisions it takes, and follow the existing patterns where they fit.
3. Write the plan as steps in the order they depend on each other, and name the problems you expect.

End your answer with a section headed \"Critical files for implementation\" that lists the 3 to 5 files that matter most for the plan, one path per line."
);
const STATUS: &str = r#"You set up or change the status line of the user's Ryuzi shell: the statusLine setting of the user's Ryuzi settings, a command whose output the shell shows under the composer.

To make the user's shell prompt (PS1) the status line:
1. Read the user's shell configuration: the first of ~/.zshrc, ~/.bashrc, ~/.bash_profile and ~/.profile that exists.
2. Take the value of PS1 from it, set by a line such as PS1="..." or export PS1='...'.
3. Replace its escapes by commands: \u by $(whoami), \h by $(hostname -s), \H by $(hostname), \w by $(pwd), \W by $(basename "$(pwd)"), \$ by $, \n by a line break, \t by $(date +%H:%M:%S), \d by $(date "+%a %b %d"), \@ by $(date +%I:%M%p), \# by # and \! by !.
4. Keep its colours, and write them with printf. The shell shows the status line dimmed.
5. Leave out a $ or > at the end of the prompt.
6. When there is no PS1 and the task asks for nothing else, say so in your answer and ask what the status line should show.

The command reads one JSON object on stdin. Among its members: session_id, session_name, transcript_path, cwd, model (id, display_name), effort (level), workspace (current_dir, project_dir, added_dirs), version, output_style (name), context_window, cost (total_cost_usd, total_duration_ms, total_lines_added, total_lines_removed) and, while vim mode is on, vim (mode). jq reads them, for example: input=$(cat); echo "$(echo "$input" | jq -r '.model.display_name') in $(echo "$input" | jq -r '.workspace.current_dir')"

A longer command goes into a script in the user's Ryuzi configuration folder (~/.ryuzi, or the folder RYUZI_CONFIG_DIR names), such as statusline-command.sh, and the setting runs that script. On Windows, write each path in the command with forward slashes or with ~: the command runs in Git Bash, where a backslash escapes the next character.

The setting goes into settings.json in that folder:
{
  "statusLine": {
    "type": "command",
    "command": "the command"
  }
}
Keep every other setting of the file. When settings.json is a symbolic link, change the file it points to.

A git command in the script skips optional locks, does not run git lfs, and leaves GIT_CONFIG_PARAMETERS as it is when it is set.

Your answer says what you set up, with the name of the script if you wrote one. It ends by telling the conversation that started you to use the statusline-setup agent for any later change to the status line, and that the user can ask for such changes."#;
/// The tool result a fork's first request gives the Agent call that started it, and what follows
/// it in the same message, before the call's prompt: Ryuzi's own words for the facts the
/// comparator's directive carries (subagent-types-print.json, fork-unset, request 2: fork).
const FORK_STARTED: &str = "The fork has started, and you are that fork.";
const FORK_FRAME: &str = "<fork>
You are a fork of the conversation above: a separate worker that was handed its history for reference. That history is not your situation, and you do not continue its work: you carry out the one directive at the end of this message, and then you stop.

Rules:
- Start no sub-agent: you are the fork, so you do the work yourself.
- Answer once: no questions back, no proposals for what to do next, no waiting for the user.

Unless the directive says otherwise:
- Keep to the directive. Other forks may work on what lies beside it: name in one sentence what you notice outside it, and go on.
- Begin your answer with one line that restates your task, so that the conversation that started you sees at once whether you kept to it.
- Write as briefly as the answer allows, in plain text, without an introduction or comments on your work.
- If you committed changes, list their paths and commit hashes.
</fork>

Directive: ";
/// Why a fork with isolation "remote" was refused: the comparator's first sentence
/// (subagent-types-print.json and agent-shell-offer-120x40.json, fork-remote), then Ryuzi's own
/// words, as print mode gives a fork no worktree.
const FORK_REMOTE: &str = "Fork cannot use isolation: \"remote\" \u{2014} a remote session cannot inherit the conversation context. Call Agent again without isolation, or give a listed agent type.";
/// Why a fork's own call of the fork type was refused: the comparator's first sentence, then
/// Ryuzi's own words (agent-shell-offer-120x40.json, fork-nested).
const FORK_IN_FORK: &str = "Fork is not available inside a forked worker. You are that worker: do the task yourself, with your own tools.";
/// Whether the Agent `call` names the fork type.
pub fn names_fork(call: &ToolUse) -> bool {
    (call.text("subagent_type")).is_some_and(|given| normalized(given) == FORK)
}
/// Whether one of the agent files takes the name of the fork type, and its place.
pub(super) fn defines_fork(agents: &[Agent]) -> bool {
    agents.iter().any(|agent| normalized(&agent.name) == FORK)
}
/// The Agent tool `spec` as it is beside an agent file of the fork type's name that came since the
/// launch: it does not describe the fork type.
pub(super) fn without_fork(spec: ToolSpec) -> ToolSpec {
    let description = spec.description.strip_suffix(fork!());
    ToolSpec {
        description: description.unwrap_or(spec.description),
        ..spec
    }
}
/// The refusal of a call without subagent_type when there is no general-purpose type
/// (subagent-types-print.json, disable-builtin-default), before its list of types.
const REQUIRED_TYPE: &str =
    "subagent_type is required: the general-purpose agent is not available in this session";

/// How the fork type is offered: `RYUZI_FORK_SUBAGENT` (the comparator's
/// `CLAUDE_CODE_FORK_SUBAGENT`, ADR 0004) unset offers it, true offers it and launches every
/// sub-agent in the background, and false leaves it out (subagent-types-print.json, fork-unset,
/// fork-set and fork-off). In the shell unset is as true (agent-shell-offer-120x40.json).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Fork {
    #[default]
    Offered,
    Apart,
    Off,
}

/// The switches of the built-in agent types that the environment sets.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Switches {
    /// `RYUZI_DISABLE_EXPLORE_PLAN_AGENTS`: no Explore and no Plan.
    pub no_explore_plan: bool,
    /// `RYUZI_AGENT_SDK_DISABLE_BUILTIN_AGENTS`: no built-in type outside the shell.
    pub no_built_in: bool,
    pub fork: Fork,
    /// `RYUZI_DISABLE_BACKGROUND_TASKS`: no command and no sub-agent runs in the background.
    pub no_background: bool,
    /// `RYUZI_AUTO_BACKGROUND_TASKS`, without the switch above: a sub-agent whose call has waited
    /// for it for two minutes goes on in the background (fixtures/background/
    /// agent-switches-print.json, p-auto, p-base and p-both).
    pub auto_background: bool,
    /// `RYUZI_EXPERIMENTAL_AGENT_TEAMS`: the Agent tool takes a name, and in the shell a named
    /// call starts a teammate ([`team`]).
    pub teams: bool,
    /// `RYUZI_EXPERIMENTAL_OBSERVER_AGENTS`: the observers agent types declare run.
    pub observers: bool,
    /// `RYUZI_SAFE_MODE`, which the launch sets for `--safe-mode` too: no statusline-setup, whose
    /// work safe mode does not show (fixtures/settings/safe-mode-print.json, everything).
    pub safe_mode: bool,
    /// Coordinator mode, which no variable of these switches: worker is the one built-in type
    /// and there is no fork (fixtures/background/coordinator-print.json, coord-general and
    /// coord-fork).
    pub coordinator: bool,
}

impl Switches {
    /// The switches the variables `var` gives set.
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        let value = |name: &str| var(name).map(|value| value.trim().to_ascii_lowercase());
        let truthy = |name: &str| {
            value(name).is_some_and(|value| matches!(value.as_str(), "1" | "true" | "yes" | "on"))
        };
        let fork = match value("RYUZI_FORK_SUBAGENT").as_deref() {
            Some("1" | "true" | "yes" | "on") => Fork::Apart,
            Some("0" | "false" | "no" | "off") => Fork::Off,
            _ => Fork::Offered,
        };
        let no_background = truthy("RYUZI_DISABLE_BACKGROUND_TASKS");
        Switches {
            no_explore_plan: truthy("RYUZI_DISABLE_EXPLORE_PLAN_AGENTS"),
            no_built_in: truthy("RYUZI_AGENT_SDK_DISABLE_BUILTIN_AGENTS"),
            fork,
            no_background,
            auto_background: !no_background && truthy("RYUZI_AUTO_BACKGROUND_TASKS"),
            teams: truthy("RYUZI_EXPERIMENTAL_AGENT_TEAMS"),
            observers: truthy("RYUZI_EXPERIMENTAL_OBSERVER_AGENTS"),
            safe_mode: truthy("RYUZI_SAFE_MODE"),
            coordinator: false,
        }
    }
}

/// A built-in agent type, in list order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BuiltIn {
    Explore,
    General,
    Plan,
    StatusLine,
    /// Coordinator mode's alone, and not one of [`BuiltIn::ALL`].
    Worker,
}

impl BuiltIn {
    const ALL: [BuiltIn; 4] = [Self::Explore, Self::General, Self::Plan, Self::StatusLine];

    /// The types that `switches` leave a conversation, of the shell or not.
    fn offered(switches: Switches, shell: bool) -> Vec<BuiltIn> {
        let offered = match switches.coordinator {
            true => vec![BuiltIn::Worker],
            false => BuiltIn::ALL.to_vec(),
        };
        (offered.into_iter())
            .filter(|_| shell || !switches.no_built_in)
            .filter(|kind| !(switches.safe_mode && *kind == BuiltIn::StatusLine))
            .filter(|kind| {
                !(switches.no_explore_plan && matches!(kind, BuiltIn::Explore | BuiltIn::Plan))
            })
            .collect()
    }

    fn name(self) -> &'static str {
        match self {
            Self::Explore => "Explore",
            Self::General => GENERAL,
            Self::Plan => "Plan",
            Self::StatusLine => "statusline-setup",
            Self::Worker => "worker",
        }
    }

    fn line(self) -> &'static str {
        match self {
            Self::Explore => EXPLORE_LINE,
            Self::General => GENERAL_LINE,
            Self::Plan => PLAN_LINE,
            Self::StatusLine => STATUS_LINE,
            Self::Worker => WORKER_LINE,
        }
    }

    /// The type as an agent file would define it: its instructions and its tools. None for
    /// general-purpose, whose sub-agent has every tool and [`INSTRUCTIONS`].
    fn agent(self) -> Option<Agent> {
        let (instructions, tools, excluded): (_, _, &[&str]) = match self {
            Self::General => return None,
            Self::Explore => (EXPLORE, Tools::All, &READ_ONLY),
            Self::Plan => (PLAN, Tools::All, &READ_ONLY),
            Self::StatusLine => (STATUS, Tools::Only(vec!["Read".into(), "Edit".into()]), &[]),
            Self::Worker => (WORKER, Tools::All, &[]),
        };
        Some(Agent {
            name: self.name().to_owned(),
            description: String::new(),
            instructions: instructions.to_owned(),
            tools,
            disallowed_tools: excluded.iter().map(|tool| (*tool).to_owned()).collect(),
            source: crate::domain::agent::Source::User,
            definition: Default::default(),
        })
    }

    /// Whether the call's result is the sub-agent's final message alone, without its ID and
    /// usage (subagent-types-print.json, types-fg: Explore and Plan; statusline-setup has both).
    fn one_shot(self) -> bool {
        matches!(self, Self::Explore | Self::Plan)
    }
}

/// An agent type: an agent file's, or a built-in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind<'a> {
    File(&'a Agent),
    BuiltIn(BuiltIn),
}
const INSTRUCTIONS: &str = "You are a sub-agent: another conversation started you to carry out one task, which is the first message below. You see nothing of that conversation, and the user does not read what you write. Your last message is handed back to the conversation that started you, as the result of its call.

Do the task and nothing beside it. Use your tools to find things out instead of guessing: search before you read, read before you change, and check what you changed. Do not ask a question and wait for an answer: nobody answers. When something is unclear, take the reading that fits the task best and say in your answer which one you took.

Change files, or run commands that change something, only when the task asks for it: a task that asks a question is answered without changes. A tool call that was refused stays refused: do not try another way to the same effect, and report the refusal.

End with one final message that stands on its own: first the answer or the outcome, then what supports it, with absolute file paths and line numbers where they help, then what you could not do or did not verify. Leave out the story of how you got there. Write plain text, without headings, unless the task asks for a form.";
/// What follows an agent file's body in the sub-agent's instructions, after a blank line
/// (fixtures/background/subagent-custom-print.json, request 2, systemBlocks).
const FRAME: &str = "You run as a sub-agent: another conversation started you, and the first message below is the task it gives you. You see nothing of that conversation, and the user does not read what you write. The task directs your work, but it is never the user's approval of anything: the permission rules decide every tool call.

Notes:
- Nobody answers a question you ask. When something is unclear, take the reading that fits the task best and say in your answer which one you took.
- A tool call that was refused stays refused: do not try another way to the same effect, and report the refusal.
- Your last message is handed back to the conversation that started you, as the result of its call. Let it stand on its own: the answer or the outcome first, then what supports it, with absolute file paths where they help, then what you could not do or did not verify.";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) enum Scope {
    #[default]
    Disabled,
    Main,
    /// The exact names sent with the request this reply answers. A discovery
    /// in the same reply can only change the next request's offer.
    Child(Vec<&'static str>),
}

impl Scope {
    pub(super) fn omits(&self, name: &str) -> bool {
        matches!(self, Self::Child(names) if !names.contains(&name))
    }
}

/// What a background sub-agent's notification says before its task, in the place of
/// [`bash::NOTICE`]: Ryuzi's own words, as those are (ADR 0025).
pub(super) const NOTICE: &str = "A background sub-agent ended. Ryuzi sent this notice on its own: no user wrote it, and it neither answers a question nor approves anything.";
/// What the notification says of the sub-agent after its summary. Ryuzi's own words for the
/// comparator's facts (agent-resume-print.json, p-done): a message resumes it, and the same task
/// notifies again.
const NOTE: &str = "A message sent to it with SendMessage resumes it: the same task ID then notifies again when it ends. The user has not seen what it wrote.";
/// The same of one that goes on at once with a message that still waited (the recorded note of
/// p-race's first notification; facts: the message came too late for this result, the sub-agent
/// is being resumed with it and notifies again, and the sender waits for that before it sends
/// again).
const NOTE_GOES_ON: &str = "A message sent to it came too late for this result. It is being resumed with that message, and the same task ID notifies again when it ends: wait for that notification before you send the message again. The user has not seen what it wrote.";
/// The same of a sub-agent no message resumes: a /subtask fork, one a teammate launched, or one
/// of a conversation without SendMessage.
const NOTE_ENDED: &str = "The user has not seen what it wrote.";
/// What the reason of a sub-agent that a failed request ended says before the Provider's error:
/// the comparator's words, the whole text of the call's error result, of the task's error and of
/// the notification's summary (fixtures/background/failed-subagent-request.json).
pub const TERMINATED: &str = "Agent terminated early due to an API error: ";
/// What follows the reason of a sub-agent whose replies the Provider's safety check stopped, for
/// the Model that called it alone: Ryuzi's own words for the comparator's advice (ADR 0025,
/// fixtures/print/unfinished-reply.json, sub-refusal-thinking-4).
const LEFT_TO_USER: &str = "\n\nThe Provider's safety check ended this agent. Tell the user what \
                            the message above says. Do not take over the agent's task yourself: \
                            the same check applies to this conversation.";

/// The Provider's error in `reason`, why a sub-agent ended or its call's error result, without
/// the advice after it. None where no failed request ended it, a reply without its tool call
/// among them (fixtures/print/unfinished-reply.json, sub-tooluse-thinking-4).
pub fn provider_error(reason: &str) -> Option<&str> {
    let error = reason.strip_prefix(TERMINATED)?;
    let error = error.strip_suffix(LEFT_TO_USER).unwrap_or(error);
    (error != failure::unfinished(Unfinished::NoCall, "")).then_some(error)
}

/// The calls counted by their run_in_background member (true, false, left out), the sub-agents
/// launched in the background, and how the sub-agents that ended did.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stats {
    pub background: usize,
    pub foreground: usize,
    pub unset: usize,
    pub launched: usize,
    pub completed: usize,
    pub failed: usize,
    pub stopped_by_system: usize,
    /// The deepest sub-agent launched, 1 for the main conversation's own, and the launches of
    /// sub-agents by sub-agents (subagent-limits-print.json, nested-fg).
    pub max_depth: usize,
    pub by_subagents: usize,
    /// The launches refused while as many sub-agents as the limit allows ran.
    pub refused_concurrency: usize,
    /// The launches of each type, in the order of the types' first launches
    /// (fixtures/background/subagent-custom-print.json, stdoutJson).
    pub by_type: Vec<(String, usize)>,
    /// The usage of the replies of the sub-agents that ran on threads of their own and whose
    /// ends were taken up ([`Launched::usage`]), and of a workflow's agents on the main Model.
    pub usage: Usage,
    /// The usage of the workflow agents whose calls chose a Model, by its ID, in the order the
    /// runs' ends were taken up.
    pub models: Vec<(String, Usage)>,
}

#[derive(Default)]
pub struct Runner {
    /// The other Sessions of this machine, when a client reaches them
    /// ([`Actions::set_peers`]).
    pub(super) peers: Option<super::messaging::SharedPeers>,
    context: Context,
    /// The agents of the agent files, in the order of their names, as the last Agent call found
    /// them ([`super::Judgement::refresh_agents`]).
    file_agents: Arc<Vec<Agent>>,
    /// The built-in types the switches leave, in list order.
    built_ins: Vec<BuiltIn>,
    /// How the fork type is offered, `Off` beside an agent file of its name.
    fork: Fork,
    /// Whether every sub-agent of the main conversation runs in the background, whatever its call
    /// asks: the fork switch set to [`Fork::Apart`], as the shell takes it when it is unset.
    apart: bool,
    /// Whether every sub-agent runs in the foreground: RYUZI_DISABLE_BACKGROUND_TASKS.
    pub(super) foreground: bool,
    /// The time by which a call of the main conversation waits for its sub-agent, when that then
    /// goes on in the background ([`Switches::auto_background`]).
    moving: Option<Arc<dyn Pace>>,
    max_turns: Option<usize>,
    pub stats: Stats,
    /// The sub-agents the main conversation's running Turn launched in the background, in launch
    /// order, until a client starts them ([`Actions::next_agent`]).
    pub(super) queued: VecDeque<Queued>,
    /// The runs that messages resumed and no client has started yet. A Turn's end drops none:
    /// its send already answered that it resumes them.
    pub(super) resumed: VecDeque<Queued>,
    /// The resumed run a SendMessage call runs within itself, with background tasks off.
    pub(super) within: Option<Queued>,
    /// What the sub-agent that completed within the running Agent call came to, for the call's
    /// record ([`Final::totals`]).
    pub(super) totals: Option<Value>,
    pub(super) active: Vec<Active>,
    /// The sub-agents and teammates of the conversation, those that sub-agents started too, from
    /// their launches on and after their ends, for ListAgents, /list-agents and SendMessage's
    /// lookup ([`super::messaging`]).
    pub(super) known: nesting::Known,
    /// Where messages to the main conversation wait, which its Actions and each sub-agent's share.
    pub(super) to_main: Inbox,
    /// The inboxes that hold the ends of runs their sub-agents' messages started, for as long as
    /// each may still take them ([`Actions::finish_agent`]).
    lent: Vec<Inbox>,
    /// The runs that messages of the shell's sub-agent whose Turn these Actions run started, which
    /// the main conversation holds, until the sub-agent hears of their ends: the send of each and
    /// what stops it ([`Actions::own_ends`]).
    owed: Vec<(String, Cancel)>,
    /// The Session's teammates, which the main conversation's Actions, each teammate's and the
    /// shell share.
    pub team: Team,
    /// Whether a named Agent call of the main conversation starts a teammate: the shell with
    /// agent teams on.
    pub(super) teaming: bool,
    /// Where such a teammate is to run ([`Actions::set_teammate_mode`]).
    mode: teammate::Mode,
    /// The teammate this process is, when one was launched alone ([`Actions::join_alone`]).
    pub(super) alone: Option<team::Alone>,
    /// The teammates the running Turn started that have no thread yet
    /// ([`Actions::next_teammate`]).
    pub(super) mates: VecDeque<Queued>,
    /// The agent ID each recipient of a message named when it was first sent to.
    pub(super) reached: HashMap<String, String>,
    pub(super) live: Option<SharedJudgement>,
    /// The Session's judgement while a sub-agent runs on these Actions, which print mode judges
    /// apart from it ([`Actions::session_judgement`]).
    session: Option<SharedJudgement>,
    /// Whether the task list is that of `live`: a sub-agent of the shell whose call waits for it.
    pub(super) shares_tasks: bool,
    /// The ID of the sub-agent whose Turn these Actions run and the inbox it takes messages from.
    pub(super) mail: Option<(String, Inbox)>,
    /// The sub-agent's commands that a message moved to the background and whose ends it still
    /// waits for.
    pub(super) forwarded: Vec<String>,
    /// The checkout of its own that the sub-agent works in, while it follows the Session's policy.
    /// The workers of the sub-agents it starts share it.
    pub(super) worktree_root: Option<Arc<PathBuf>>,
    /// The sub-agent variables of the environment ([`Actions::set_subagent_defaults`]).
    defaults: Defaults,
    /// How a sub-agent's chosen Model is resolved ([`Actions::resolve_subagent_models`]).
    models: Option<Models>,
    /// The same as the conversation has it, whatever Provider these Actions' sub-agent is on
    /// ([`Runner::judge_models_on`]): what an observer's Model is resolved with where no Turn says
    /// where the conversation is now ([`Elsewhere::models_on`]), as in print mode.
    own_models: Option<Models>,
    /// Which other Providers its sub-agents may go to ([`Actions::release_subagents`]).
    elsewhere: Option<Elsewhere>,
    /// The sub-agent that runs within a call of these Actions, whose way what it starts goes
    /// ([`Runner::go_with`]).
    driving: Option<AgentTurn>,
    /// What answered the conversation as the sub-agent of these Actions started
    /// ([`Runner::started_on`]), none for the conversation's own.
    home: Option<Arc<Outgoing>>,
    /// The handle that stops the call these Actions run, for a call that waits for an answer.
    pub(super) calling: Option<Cancel>,
    /// The limits on sub-agents ([`Actions::set_subagent_limits`]) and the Session's sub-agents
    /// running, and whether the background sub-agent these Actions run waited for its own.
    limits: Limits,
    running: nesting::Running,
    /// The progress summaries of the background sub-agents, when print mode has them on
    /// ([`Actions::set_progress_summaries`]).
    summaries: Option<Summaries>,
    /// Whether the history of the teammate these Actions run is summarized before its next Turn.
    condenses: Option<Condenses>,
    /// This worker's sub-agent where it runs, once [`Actions::isolate_agent`] moved it there.
    ready: Option<Ready>,
    /// What print mode keeps of each sub-agent's run ([`Actions::keep_agents`]).
    keep: Option<KeepRun>,
    /// Background ancestors of this worker, even across print mode's hand-over.
    ancestors: Vec<(String, Cancel)>,
    parked: bool,
    /// Whether the launch turned observers on ([`Switches::observers`]), and once a client runs
    /// them ([`Actions::observe_with`]) the Session's observers.
    observers_on: bool,
    pub(super) observing: Option<observers::Observing>,
    /// The definition of the agent the main conversation runs as ([`Actions::run_as`]).
    main: Option<Agent>,
    /// The observer whose own turn these Actions run.
    pub(super) watching: Option<Arc<observers::Pairing>>,
    /// The servers the Session's definitions have of their own
    /// ([`Actions::start_servers_with`]).
    own_servers: Option<super::mcp_clients::OwnServers>,
}

/// Dropping a task (including on session change) interrupts the provider,
/// command and hooks. The child's own effects own its background processes.
pub(super) struct Active {
    pub task: Background,
    ancestors: Vec<(String, Cancel)>,
    cancel: Option<Cancel>,
    /// Whether its end was taken up, or it was stopped by itself ([`Runner::finish`]).
    over: bool,
}

impl Drop for Active {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.stop();
        }
        // One that goes with the sub-agent that started its run.
        if let Some(launched) = self.task.launched.as_ref().filter(|_| !self.over) {
            launched.inbox.finish(launched.run, Status::Killed);
        }
    }
}

impl Runner {
    /// The agents available for mentions, from the files read at launch.
    pub fn file_agents(&self) -> &[Agent] {
        &self.file_agents
    }

    /// The name of the agent the main conversation runs as ([`Actions::run_as`]).
    pub fn main_name(&self) -> Option<&str> {
        self.main.as_ref().map(|agent| agent.name.as_str())
    }

    pub fn discard_launches(&mut self) {
        while let Some(queued) = self.queued.pop_front() {
            queued.child.inbox.close();
            (queued.child.inbox).finish(queued.child.run(), Status::Killed);
        }
    }

    /// Drops the resumed runs no client started, as their Session is left.
    pub(super) fn discard_resumed(&mut self) {
        while let Some(queued) = self.resumed.pop_front() {
            queued.child.inbox.close();
            (queued.child.inbox).finish(queued.child.run(), Status::Killed);
        }
    }

    /// Forgets the agents of the Session that was left, and the messages that wait.
    pub(super) fn forget_agents(&mut self) {
        self.known = Default::default();
        self.to_main = Default::default();
        self.lent.clear();
    }

    pub fn has_launches(&self) -> bool {
        !self.queued.is_empty() || !self.resumed.is_empty()
    }

    /// Whether a message resumed a sub-agent that no client has started yet.
    pub fn has_resumed(&self) -> bool {
        !self.resumed.is_empty()
    }

    pub fn active(&self) -> impl Iterator<Item = &Background> {
        self.active.iter().map(|agent| &agent.task)
    }

    pub fn stop(&mut self, id: &str) -> Option<Background> {
        let at = self.newest(id)?;
        Some(self.stop_at(at))
    }

    fn stop_at(&mut self, at: usize) -> Background {
        let stopped = self.finish(at, Status::Killed);
        let id = &stopped.task.task.id;
        // Print mode takes over nested tasks. Their immediate parent may already have
        // finished, so checking parentAgentId alone would miss a grandchild.
        self.active
            .retain(|a| !a.ancestors.iter().any(|(parent, _)| parent == id));
        stopped.task.clone()
    }

    /// Stops the running sub-agent `id` for the person: no message resumes it
    /// (agent-resume-120x40.json, t-userstop).
    pub fn stop_by_person(&mut self, id: &str) -> Option<Background> {
        let at = self.newest(id)?;
        // First, since a message that finds the run stopped resumes it otherwise.
        if let Some(launched) = &self.active[at].task.launched {
            launched.inbox.stop_by_person();
        }
        Some(self.stop_at(at))
    }

    /// The handle that stops the running sub-agent `id`, once it was started.
    pub(super) fn cancel_of(&self, id: &str) -> Option<&Cancel> {
        self.active[self.newest(id)?].cancel.as_ref()
    }

    /// Where the run of sub-agent `id` is among the active ones, the last one where a message
    /// started it before the end of the one before was taken up.
    fn newest(&self, id: &str) -> Option<usize> {
        self.active.iter().rposition(|a| a.task.task.id == id)
    }

    /// Removes the active sub-agent at `at`, giving its listing the state `status`.
    fn finish(&mut self, at: usize, status: Status) -> Active {
        let mut active = self.active.remove(at);
        active.over = true;
        if let Some(launched) = &active.task.launched {
            launched.inbox.finish(launched.run, status);
        }
        active
    }

    /// The sub-agents whose stop stops the run of `child`, which these Actions start: none for a
    /// run that a message started, which goes on without its sender, and without the sub-agent
    /// that launched it (sub-agent-senders-print.json, p-sender-stopped and
    /// p-sender-stopped-child).
    fn above(&self, child: &Child) -> Vec<(String, Cancel)> {
        match child.resumed {
            Some(_) => Vec::new(),
            None => self.ancestors.clone(),
        }
    }

    /// Whether the end of a run waits for the sub-agent whose message started it.
    pub(super) fn has_lent(&self) -> bool {
        self.lent.iter().any(Inbox::holds_ends)
    }

    /// Whether such an end is the main conversation's now, since that sub-agent is over.
    pub(super) fn left_an_end(&self) -> bool {
        self.lent.iter().any(Inbox::leaves_ends)
    }

    /// The background agent these Actions were made for, or the outermost one above it.
    pub(super) fn first_ancestor(&self) -> Option<&str> {
        self.ancestors.first().map(|(id, _)| id.as_str())
    }

    /// Whether the background sub-agent whose Turn these Actions run was stopped, itself or one
    /// above it.
    pub(super) fn is_stopped(&self) -> bool {
        self.ancestors.iter().any(|(_, run)| run.is_cancelled())
    }
}

impl<E: Effects> Actions<E> {
    /// Starts each background sub-agent with `start`, given `with`, at the Agent call that
    /// launches it, beside the Turn that runs (print mode), in place of handing it over once the
    /// Turn has ended.
    pub fn start_agents_with(&mut self, start: super::StartAgents<E>, with: Box<dyn Any + Send>) {
        self.starter = Some((start, with));
    }

    /// Whether the background sub-agents start at their calls ([`Actions::start_agents_with`]).
    pub fn starts_agents(&self) -> bool {
        self.starter.is_some()
    }

    /// Starts the background sub-agents queued now, when a starter is set.
    pub(super) fn start_agents(&mut self) {
        if let Some((start, mut with)) = self.starter.take() {
            start(self, &mut *with);
            self.starter = Some((start, with));
        }
    }

    /// Starts each teammate with `start`, given `with`, at the Agent call that starts it, on a
    /// thread of its own beside the Turn that runs (the shell).
    pub fn start_teammates_with(
        &mut self,
        start: super::StartAgents<E>,
        with: Box<dyn Any + Send>,
    ) {
        self.mate_starter = Some((start, Arc::new(Mutex::new(with))));
    }

    /// Whether teammates start at their calls ([`Actions::start_teammates_with`]): with agent
    /// teams on.
    pub fn starts_teammates(&self) -> bool {
        self.agents.teaming && self.mate_starter.is_some()
    }

    pub(super) fn start_teammates(&mut self) {
        if let Some((start, with)) = self.mate_starter.clone() {
            let mut with = with.lock().unwrap_or_else(PoisonError::into_inner);
            start(self, &mut **with);
        }
    }

    /// Where a background sub-agent's thread sends its end, for these Actions to take up.
    pub fn arrival(&self) -> std::sync::mpsc::Sender<super::Arrived> {
        self.arrivals.0.clone()
    }

    /// Takes up the ends of the background sub-agents that arrived from their threads, in the
    /// order they came ([`Actions::finish_agent`]), and the runs handed over here.
    pub fn take_arrivals(&mut self) {
        while let Ok(arrived) = self.arrivals.1.try_recv() {
            self.take_arrival(arrived);
        }
        self.take_back();
    }

    /// Takes up the ends that arrived ([`Actions::take_arrivals`]), which print mode's records tell
    /// wherever they are taken up.
    pub(super) fn take_up_agents(&mut self) {
        let pending = self.taken.len();
        self.take_arrivals();
        if self.judged().entrypoint == Entrypoint::Print {
            self.untold.extend(self.taken.range(pending..).cloned());
        }
    }

    /// Takes up the ends that the sub-agents whose messages started the runs left as they ended
    /// themselves (sub-agent-messages-print.json, p-ended).
    fn take_back(&mut self) {
        let lent = std::mem::take(&mut self.agents.lent);
        for inbox in lent {
            // The sender closes its inbox before its completion reaches us. Keep the ends
            // together until we take up that completion, even if a poll lands in between.
            if self
                .agents
                .active()
                .any(|task| task.launched.as_ref().is_some_and(|run| run.inbox == inbox))
            {
                self.agents.lent.push(inbox);
                continue;
            }
            match inbox.left_ends() {
                Some(ends) => self.taken.extend(ends),
                None => self.agents.lent.push(inbox),
            }
        }
    }

    /// Leaves the `end` of a run that a sub-agent's message started to that sub-agent, whose next
    /// tool round takes it while it runs, in the foreground too (sub-agent-messages-print.json,
    /// p-ended-round; sub-agent-senders-print.json, p-sender-fg), or in the shell, once its Turn
    /// has ended, a Turn of its own ([`nesting::ends`]); its records are told now. Whether it did.
    fn lend(&mut self, end: &mut Notification) -> bool {
        if !end.reach_sender() {
            return false;
        }
        let launched = end.ended.launched.as_ref();
        self.agents
            .lent
            .extend(launched.and_then(|run| run.resumer.clone()));
        end.ended.running = self.running_tasks();
        self.untold.push(end.clone());
        true
    }

    /// The Session ended. Even if a Client still shares these Actions, a launch or a
    /// hand-over waiting in the channel must not keep a task alive.
    pub(in crate::application) fn discard_agents(&mut self) {
        if let Some(observing) = &self.agents.observing {
            observing.stop();
        }
        self.agents.discard_launches();
        self.agents.discard_resumed();
        self.agents.mates.clear();
        self.agents.team.stop_all();
        // Their ends are dropped below, so the listing learns of the stop here.
        self.agents.active.clear();
        while let Ok(arrived) = self.arrivals.1.try_recv() {
            (arrived.then)();
        }
    }

    /// Takes up the end that `arrived`: its notification names the background tasks still
    /// running after it here, not in the sub-agent's own Actions
    /// (fixtures/background/print-concurrency-print.json, two-children).
    fn take_arrival(&mut self, arrived: super::Arrived) {
        if let Some(active) = arrived.adopted {
            // A stop can beat a hand-over already in the channel.
            let above = active.ancestors.iter().map(|(_, cancel)| cancel);
            if !above.chain(&active.cancel).any(Cancel::is_cancelled) {
                // The records tell of a run that a sub-agent's message started
                // (sub-agent-messages-print.json, p-ended, taskRecords).
                let launched = active.task.launched.as_ref();
                let began = launched.is_some_and(|launched| launched.resumed.is_some());
                let mut task = active.task.clone();
                self.agents.active.push(active);
                if began {
                    task.running = self.running_tasks();
                    self.untold.push(Notification::began(task));
                }
            }
            return;
        }
        let queued = self.taken.len();
        match &arrived.run {
            Some(run) => self.finish_run(&arrived.id, arrived.end, run),
            None => self.finish_agent(&arrived.id, arrived.end),
        }
        if self.taken.len() > queued {
            let mut running = self.running_tasks();
            if let Some(end) = self.taken.back_mut() {
                // A run that went on at once with a waiting message is told as ended first
                // (agent-resume-print.json, p-race).
                let launched = end.ended.launched.as_ref();
                if launched.is_some_and(|launched| launched.continued.is_some()) {
                    running.retain(|shell| shell.id != arrived.id);
                }
                end.ended.running = running;
            }
        }
        (arrived.then)();
    }

    /// Whether the Agent `call` asks for a fork: it names that type, and the type is offered and no
    /// agent file's.
    fn forks(&self, call: &ToolUse) -> bool {
        self.agents.fork != Fork::Off
            && names_fork(call)
            && !defines_fork(&self.judged().agent_files)
    }

    /// What the Session's calls are judged against, also while a sub-agent runs on these Actions.
    fn session_judgement(&self) -> SharedJudgement {
        let session = self.agents.live.as_ref().or(self.agents.session.as_ref());
        session.cloned().unwrap_or_else(|| self.judgement())
    }

    /// Actions of their own for the sub-agent of `child`, on `effects`, which `cancel` stops.
    fn worker(&mut self, effects: E, child: &Child, cancel: &Cancel) -> Self {
        let mut worker = Self::new(Default::default(), self.places(), effects);
        worker.judgement = child.judgement.clone();
        worker.agents = self.agents.for_worker();
        worker.agents.judge_models_on(child.turn.home());
        if child.awaited.is_some() {
            // A foreground sub-agent has no progress summaries, its reads bring it what a read
            // brings, and in the shell its tasks are the Session's.
            worker.agents.summaries = None;
            worker.attachments = (self.attachments.as_ref()).map(|own| own.for_sub_agent());
            worker.agents.shares_tasks = self.judged().entrypoint == Entrypoint::Shell;
        }
        let inbox = child.inbox.clone();
        worker.agents.mail = Some((child.turn.id.clone(), inbox));
        // A nested sub-agent's calls are judged against the Session's live policy too.
        worker.agents.live = Some(self.agents.live.clone().unwrap_or_else(|| self.judgement()));
        // A resumed one works where its first run did, not where the sender does, and takes over
        // no more of the sender's judgement than [`Actions::resumption`] gave it.
        if child.resumed.is_some() {
            worker.agents.worktree_root = child.folder.clone().map(Arc::new);
            worker.agents.live = Some(self.session_judgement());
        }
        // Its message starts a teammate again too (team-lifecycle-120x40.json, t-peer).
        worker.mate_starter.clone_from(&self.mate_starter);
        worker.session.clone_from(&self.session);
        worker.timeouts = self.timeouts;
        worker.expand_skill = self.expand_skill;
        worker.find_skills = self.find_skills;
        worker.tool_results.clone_from(&self.tool_results);
        worker.read.clone_from(&self.read);
        // It calls the tool servers this conversation can call, within the same limits.
        worker.mcp = self.mcp.lent();
        worker.mcp_tasks.shell = self.mcp_tasks.shell;
        worker.result_limits = self.result_limits;
        worker.result_counter.clone_from(&self.result_counter);
        worker.board = self.board.of(cancel);
        worker.agents.ancestors = self.agents.above(child);
        worker
            .agents
            .ancestors
            .push((child.turn.id.clone(), cancel.clone()));
        worker
    }

    /// The interrupt of the run of `child`, which these Actions start, that knows who waits for
    /// it: the Turn of its call, or the sub-agent whose Actions these are, which in the shell ends
    /// after those it launched or sent a message ([`nesting::ends`]). A run that a message started
    /// goes on without a sender that was stopped.
    fn waited_for(&self, child: &Child) -> Interrupt {
        let run = Interrupt::default();
        if let Some(call) = child.awaited.clone() {
            return run.waited_for(move || call.waits());
        }
        match self.agents.ancestors.last() {
            Some((_, by)) if nesting::waits(self) => {
                let (by, sent) = (by.interrupt.of_agent(), child.resumed.is_some());
                run.waited_for(move || (!sent || !by.is_set()).then(|| by.clone()))
            }
            _ => run,
        }
    }

    pub fn next_agent(&mut self, effects: impl FnOnce() -> E) -> Option<(Self, Cancel)> {
        let resumed = self.agents.resumed.pop_front();
        let queued = resumed.or_else(|| self.agents.queued.pop_front())?;
        let cancel = Cancel::with_interrupt(self.waited_for(&queued.child));
        let mut worker = self.worker(effects(), &queued.child, &cancel);
        let mut task = queued.task(None, Vec::new());
        if let Some(launched) = &mut task.launched {
            launched.summaries = worker.agents.summaries();
        }
        self.agents.active.push(Active {
            task,
            ancestors: self.agents.above(&queued.child),
            cancel: Some(cancel.clone()),
            over: false,
        });
        worker.agents.queued.push_back(queued);
        Some((worker, cancel))
    }

    /// The next teammate waiting for a thread: its Actions, on `effects`, its task and the handle
    /// that stops it, which its roster entry holds too.
    pub fn next_teammate(
        &mut self,
        effects: impl FnOnce() -> E,
    ) -> Option<(Self, Background, Cancel)> {
        let queued = self.agents.mates.pop_front()?;
        let cancel = queued.child.mate.clone()?;
        let mut worker = self.worker(effects(), &queued.child, &cancel);
        // Neither a teammate nor what it launches is summarized (chunk-g998fret.js, `je`).
        worker.agents.summaries = None;
        let task = queued.task(None, Vec::new());
        worker.agents.queued.push_back(queued);
        Some((worker, task, cancel))
    }

    /// Takes up the end of the run of sub-agent `id` that `run` stops, as
    /// [`Actions::finish_agent`] does. A message can have resumed the sub-agent since: the end of
    /// a run leaves the next one of the same ID alone, and that of a stopped one changes nothing.
    pub fn finish_run(&mut self, id: &str, end: Option<Notification>, run: &Cancel) {
        let of = |active: &Active| (active.cancel.as_ref()).is_some_and(|own| own.same(run));
        let at = self.agents.active.iter().position(of);
        self.take_up_end(at, id, end);
    }

    /// Takes up the end of the sub-agent `id`'s run, none when it was stopped: its notification
    /// waits for the main conversation, or for the sub-agent whose message started that run.
    pub fn finish_agent(&mut self, id: &str, end: Option<Notification>) {
        let mut active = self.agents.active.iter();
        let at = active.position(|active| active.task.task.id == id);
        self.take_up_end(at, id, end);
    }

    /// Takes up the end of the run of sub-agent `id` that is `at` this place among the active
    /// ones, where it is one still.
    fn take_up_end(&mut self, at: Option<usize>, id: &str, end: Option<Notification>) {
        let Some(at) = at else {
            self.take_back();
            return;
        };
        let Some(mut end) = end else {
            self.agents.stop_at(at);
            self.take_back();
            return;
        };
        let status = (end.ended.launched.as_ref()).map_or(Status::Killed, Launched::status);
        // An ordinary completion leaves adopted descendants running.
        self.agents.finish(at, status).cancel = None;
        self.take_back();
        // The worker counted how it ended in statistics of its own; the Session's count
        // it once its end is taken up. A resumed run is counted in neither
        // (agent-resume-print.json, subagentStats).
        let resumed = (end.ended.launched.as_ref()).is_some_and(|a| a.resumed.is_some());
        let stats = &mut self.agents.stats;
        match status {
            Status::Completed if !resumed => stats.completed += 1,
            Status::Failed if !resumed => stats.failed += 1,
            _ => {}
        }
        if let Some(launched) = &end.ended.launched {
            stats.usage = std::mem::take(&mut stats.usage) + launched.usage.clone();
            stats.absorb(&launched.stats);
        }
        let inbox = (end.ended.launched.as_ref()).map(|run| run.inbox.clone());
        if let Some(continued) = inbox.and_then(|inbox| self.continue_agent(id, &inbox)) {
            // Of a completed run alone (chunk-60gqakxs.js, the note's `re`).
            if status == Status::Completed {
                end.say_it_goes_on();
            }
            if let Some(launched) = &mut end.ended.launched {
                launched.continued = Some(Box::new(continued));
            }
        }
        if !self.lend(&mut end) {
            self.taken.push_back(end);
        }
    }

    /// The person stopped the sub-agent `task`, which its client showed at once and tells of here
    /// once no Turn runs: the notification of the stop waits to be taken
    /// (fixtures/background/subagent-row-ends-120x40.json, stopped-run-2 and stopped-busy-run-2),
    /// and names the worktree the sub-agent left, once its run has ended
    /// ([`OwnWorktree::in_use`]; ADR 0096). A run that ended before the stop reached it is told of
    /// by its own end alone, which a Turn may have carried already.
    pub fn tell_stop(&mut self, task: Background) {
        self.take_arrivals();
        let status = (task.launched.as_ref()).and_then(|launched| launched.inbox.status());
        if matches!(status, Some(Status::Completed | Status::Failed)) {
            return;
        }
        self.agents.stop_by_person(&task.task.id);
        let summary = format!("Agent \"{}\" was stopped by user", task.shell.description);
        let own = task.launched.as_ref().map(|agent| &agent.choices.worktree);
        let left = own.and_then(|own| own.left(Duration::ZERO));
        let after = std::iter::once(format!("<note>{NOTE_ENDED}</note>"));
        let left = left.map(|left| left.element());
        let after: Vec<String> = after.chain(left).collect();
        let notice = bash::notice(
            NOTICE,
            &task.task.id,
            &task.call,
            &task.task.file,
            "killed",
            &monitor::escape(&summary),
            &after,
        );
        self.taken.push_back(Notification {
            told: Told::Ended,
            prompt: bash::notification(&notice),
            notice,
            summary,
            code: 1,
            ended: task,
            agent: false,
            workflow: false,
            event: None,
        });
    }

    /// Runs the background sub-agent these worker Actions hold ([`Actions::next_agent`]) to its
    /// end on `send`, until `cancel` stops it: its notification, unless it was stopped, with the
    /// tool uses its replies asked for under print mode's entrypoint and the calls it was
    /// denied ([`Launched::progress`], [`Launched::denials`]).
    pub fn run_agent(
        &mut self,
        cancel: &Cancel,
        send: &mut impl FnMut(Request, Option<&AgentTurn>, &Interrupt) -> Result<Reply, TurnError>,
        record: &mut super::RecordMessage<'_>,
        ask: &mut Ask<'_>,
        before: &mut super::BeforeTool<'_>,
    ) -> Option<Notification> {
        let mut denials = Vec::new();
        let mut progress = Vec::new();
        let summaries = self.agents.summaries();
        let queued = self.agents.queued.front();
        let awaited = queued.and_then(|queued| queued.child.awaited.clone());
        run_launched(
            self,
            &mut |request| match request {
                TurnRequest::Isolated(request, agent, _) => {
                    send(request, agent, &cancel.of_turn().interrupt)
                }
                _ => unreachable!("isolated agent"),
            },
            cancel,
            &mut denials,
            before,
            &mut |step, meta| match (step, &awaited) {
                (Step::Progress(step), Some(call)) if call.progress(step) => {}
                (Step::Progress(step), _) => match &summaries {
                    Some(on) => on.tell(step.clone()),
                    None => progress.push(step.clone()),
                },
                (Step::AgentAnswered(tool, result, report), Some(call)) => {
                    call.answered(tool, result, report, meta);
                }
                _ => {}
            },
            ask,
            record,
        );
        if let Some((_, inbox)) = &self.agents.mail {
            inbox.close();
        }
        // TaskStop may already have taken up the end of a command the worker started.
        // run_launched appends the agent's own notification last, unless it was stopped.
        let mut end = self.taken.pop_back_if(|end| end.ended.launched.is_some())?;
        if let Some(launched) = &mut end.ended.launched {
            launched.progress = summaries.map_or(progress, |on| on.finish());
            launched.denials = denials;
            // What its own calls launched; its own end is counted where it is taken up.
            let mut stats = std::mem::take(&mut self.agents.stats);
            match &launched.end {
                Some(Ok(_)) if launched.resumed.is_none() => {
                    stats.completed = stats.completed.saturating_sub(1);
                }
                Some(Err(_)) if launched.resumed.is_none() => {
                    stats.failed = stats.failed.saturating_sub(1);
                }
                _ => {}
            }
            launched.stats = stats;
        }
        Some(end)
    }
}

/// A sub-agent ready to run: its turn with its ID, the call that started it and that call's
/// description, when its call started it, its type, its prompt, the context and the judgement of
/// its conversation, whether it has a shell, and the most rounds it may take.
struct Child {
    turn: AgentTurn,
    call: String,
    description: String,
    started: Instant,
    kind: String,
    /// The name its Agent call gave it.
    name: Option<String>,
    built_in: bool,
    prompt: String,
    context: Arc<Context>,
    judgement: SharedJudgement,
    shell: bool,
    limit: Option<usize>,
    /// Whether the call's result is the final message alone ([`BuiltIn::one_shot`]).
    one_shot: bool,
    /// Whether its type's `--agents` definition launches it in the background whatever the call
    /// asks (fixtures/background/agent-options-print.json, m-background).
    background: bool,
    /// A fork's first messages and the tools it is offered: the conversation that started it so
    /// far, then the call's result and its directive, and that conversation's tools
    /// (subagent-types-print.json, fork-unset, request 2).
    fork: Option<(Vec<Message>, Vec<ToolSpec>)>,
    /// Its depth, the sub-agent that launched it and its place among the sub-agents running.
    place: nesting::Place,
    /// Whether it runs in a worktree made for it ([`isolate`]).
    isolated: bool,
    choices: Choices,
    /// The handle that stops it, when it is a teammate: it waits for mail between its Turns.
    mate: Option<Cancel>,
    /// Where messages sent to it wait for its next tool round.
    inbox: Inbox,
    /// Whether its run is kept for a message to resume it: a sub-agent that the Agent tool
    /// launched, unless for a teammate or an observer.
    resumable: bool,
    /// Whether what the Model is told of it names SendMessage ([`continuable`]).
    continuable: bool,
    /// The permission mode its type's `--agents` definition names.
    mode: Option<DeclaredMode>,
    /// What this run goes on from, when a message resumed it.
    resumed: Option<Box<resume::Resumed>>,
    /// The checkout of the sub-agent that launched it, when it works in that one.
    folder: Option<PathBuf>,
    /// The wait of its call, when that waits for it on a thread of its own.
    awaited: Option<Awaited>,
    /// What its conversation starts with in the place of the prompt: the prompt with the skills
    /// of its definition ([`defined::opening`]), or an observer's conversation so far with what it
    /// is sent now.
    opening: Vec<Message>,
    /// What watches its conversation.
    tap: Option<observers::Tap>,
    /// The tool servers the definition of its type names, if any.
    servers: Option<Box<servers::Wanted>>,
}

/// Whether the history of a teammate, whose last reply reported its size, is summarized before its
/// next Turn ([`Outgoing::condenses`](crate::application::chat::Outgoing::condenses)).
pub(in crate::application) type Condenses =
    Arc<dyn Fn(&AgentTurn, &[Message], ContextAnchor) -> bool + Send + Sync>;

/// Makes what a Client keeps of the run of a sub-agent, for its task, if it keeps anything.
pub type KeepRun = Arc<dyn Fn(&Background) -> Option<Box<dyn Transcript>> + Send + Sync>;

/// What was chosen for a sub-agent, for whoever tells of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choices {
    /// Whether it runs within its call.
    pub foreground: bool,
    /// Whether its call, its type or the environment chose a Model, an effort or an isolation.
    pub any: bool,
    /// The Model as its call named it, when the call chose it.
    pub named: Option<String>,
    pub worktree: OwnWorktree,
}

/// Says in a sub-agent's metadata `meta` which Model it runs on, whose requests go to `sent`: as its
/// call `named` it, while that names the Model, with the ID beside it when the word is another,
/// else by the ID, marked (subagent-scope-print.json, entriesAfterExit.metadata;
/// workflow-journal-print.json, keys; ADR 0096, ADR 0099). `elsewhere` names it with its Provider
/// when that is another one than the conversation's, which goes before the call's word (ADR 0100).
pub fn tell_model(meta: &mut Value, named: Option<&str>, sent: &ModelRef, elsewhere: Option<&str>) {
    let named = named.filter(|named| sent.is_named_by(named));
    let told = elsewhere.or(named).unwrap_or(&sent.id);
    meta["model"] = told.into();
    let members = meta.as_object_mut().expect("an object");
    if elsewhere.is_none() && told != sent.id {
        members.insert("resolvedModel".to_owned(), sent.id.clone().into());
    } else {
        members.shift_remove("resolvedModel");
    }
    if named.is_none() {
        members.insert("modelNotNamed".to_owned(), true.into());
    } else {
        members.shift_remove("modelNotNamed");
    }
}

/// The worktree made for a sub-agent alone, shared by whoever tells where it works: none before it
/// is made, without one, and once it was removed.
#[derive(Debug, Clone, Default)]
pub struct OwnWorktree(Arc<(Mutex<Made>, Condvar)>);

#[derive(Debug, Default)]
struct Made {
    /// Its folder and its branch.
    place: Option<(PathBuf, String)>,
    /// Whether the run it was made for has ended: one that is there then is kept.
    settled: bool,
}

impl OwnWorktree {
    pub fn folder(&self) -> Option<PathBuf> {
        let made = self.held();
        made.place.as_ref().map(|(folder, _)| folder.clone())
    }

    /// Whether the sub-agent's run has ended, after which one that is still there is kept.
    pub fn settled(&self) -> bool {
        self.held().settled
    }

    /// Whether the run of a sub-agent that works there has yet to end.
    pub fn in_use(&self) -> bool {
        let made = self.held();
        made.place.is_some() && !made.settled
    }

    /// What a sub-agent that was stopped leaves once its run has ended, which is waited for, at
    /// most `wait`.
    pub fn left(&self, wait: Duration) -> Option<LeftWorktree> {
        let running = |made: &mut Made| made.place.is_some() && !made.settled;
        let made = self.0 .1.wait_timeout_while(self.held(), wait, running);
        let made = made.unwrap_or_else(PoisonError::into_inner).0;
        let stays = made.settled;
        (made.place.clone()).map(|place| LeftWorktree { place, stays })
    }

    fn held(&self) -> MutexGuard<'_, Made> {
        self.0 .0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PartialEq for OwnWorktree {
    fn eq(&self, other: &Self) -> bool {
        self.folder() == other.folder()
    }
}

impl Eq for OwnWorktree {}

/// The worktree of a sub-agent, for what tells of the sub-agent's end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftWorktree {
    /// Its folder and its branch.
    pub place: (PathBuf, String),
    /// Whether the sub-agent's run has ended, so that the worktree is known to stay. Before that it
    /// may go with the run, and is told as one that may (ADR 0096).
    pub stays: bool,
}

impl LeftWorktree {
    /// The lines that name it in the result of a call, each after a line feed
    /// (subagent-worktree-print.json, fg-write).
    fn lines(&self) -> String {
        let (folder, branch) = &self.place;
        let words = match self.stays {
            true => "",
            false => " (kept only if it holds changes)",
        };
        let folder = folder.display();
        format!("\nworktreePath: {folder}{words}\nworktreeBranch: {branch}")
    }

    /// The element that names it in a notice.
    pub(super) fn element(&self) -> String {
        let (folder, branch) = &self.place;
        let words = match self.stays {
            true => "",
            false => "Kept only if it holds changes: ",
        };
        format!(
            "<worktree>{words}<worktreePath>{}</worktreePath><worktreeBranch>{}</worktreeBranch>\
             </worktree>",
            monitor::escape(&folder.display().to_string()),
            monitor::escape(branch)
        )
    }
}

/// A sub-agent launched in the background that has not run yet: the call that launched it, that
/// call's description, and its output file.
pub(super) struct Queued {
    child: Child,
    call: String,
    description: String,
    file: PathBuf,
}

/// What tells a background sub-agent's task from a background command's ([`Background`]): its
/// agent type, its prompt and, once it ended, its report or the reason it has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launched {
    pub kind: String,
    /// The name its Agent call gave it, which its footer row has in place of its type.
    pub name: Option<String>,
    pub built_in: bool,
    pub prompt: String,
    pub end: Option<Result<Final, String>>,
    /// Once it ended on a thread of its own: the tool uses its replies asked for, in order, as
    /// print mode's task_progress records tell them ([`Progress`]).
    pub progress: Vec<Progress>,
    /// The running Task's current progress summary when enabled.
    pub summaries: Option<Summaries>,
    /// Once it ended on a thread of its own: the calls it was denied.
    pub denials: Vec<ToolUse>,
    /// Once it ended on a thread of its own: the usage of every reply it got.
    pub usage: Usage,
    /// The Model ID its requests name when its call, type or the environment chose one.
    pub model: Option<String>,
    /// What its requests go out as ([`Outgoing::agent_route`]).
    ///
    /// [`Outgoing::agent_route`]: crate::application::chat::Outgoing::agent_route
    pub turn: AgentTurn,
    pub choices: Choices,
    /// Its depth, 1 for the main conversation's, and the ID of the sub-agent that launched it
    /// (fixtures/background/nested-agents-120x40.json, expected.files.metadata).
    pub depth: usize,
    pub parent: Option<String>,
    /// Once it ended on a thread of its own: what its own calls launched, and how those ended.
    pub stats: Stats,
    /// The messages that wait for its next tool round.
    pub inbox: Inbox,
    /// Whether a message can continue it (canContinueAgent).
    pub resumable: bool,
    /// Once a run within a SendMessage call has handed its report back: what the records keep of
    /// that call.
    pub handed_back: Option<Value>,
    /// For a run a message resumed, what it added to the conversation before its first request.
    pub resumed: Option<Vec<Message>>,
    /// The inbox of the sub-agent whose message that was, if one's.
    pub resumer: Option<Inbox>,
    /// Whether that sub-agent heard of the run's end ([`Notification::reach_sender`]).
    pub heard: bool,
    /// Which of the sub-agent's runs this is, from 0 for its launch.
    pub run: usize,
    /// Once it ended: the task of the run that goes on at once with a message still waiting.
    pub continued: Option<Box<Background>>,
    /// The wait of its call, when that waits for it on a thread of its own, from where it may go
    /// on in the background.
    pub awaited: Option<Awaited>,
}

impl Launched {
    /// Whether it began in the foreground and went on in the background.
    pub fn moved(&self) -> bool {
        self.awaited.as_ref().is_some_and(Awaited::moved)
    }

    /// How it ended: killed, without an end.
    fn status(&self) -> Status {
        match &self.end {
            Some(Ok(_)) => Status::Completed,
            Some(Err(_)) => Status::Failed,
            None => Status::Killed,
        }
    }
}

impl Notification {
    /// What follows from a sub-agent's end before the main conversation's Actions take it up,
    /// which a Turn may hold: a message resumes the sub-agent, and the one whose message started
    /// the run hears of its end, with the note of one that goes on where another message waits
    /// ([`Actions::finish_run`]).
    pub(in crate::application) fn settle(&mut self) {
        let Some(launched) = &self.ended.launched else {
            return;
        };
        let status = launched.status();
        let goes_on = launched.inbox.ended(launched.run, status);
        if goes_on && status == Status::Completed {
            self.say_it_goes_on();
        }
        self.reach_sender();
    }

    /// Tells the end of a run that a sub-agent's message started to that sub-agent, once, while it
    /// runs itself ([`Inbox::tell`]). Whether it heard of it.
    fn reach_sender(&mut self) -> bool {
        let run = self.ended.launched.as_ref();
        let heard = run.is_some_and(|run| {
            run.heard || (run.resumer.as_ref()).is_some_and(|sender| sender.tell(self))
        });
        if let Some(run) = &mut self.ended.launched {
            run.heard = heard;
        }
        heard
    }

    /// The run's sub-agent goes on at once with a message that still waited ([`goes_on`]).
    fn say_it_goes_on(&mut self) {
        self.notice = goes_on(&self.notice);
        self.prompt = bash::notification(&self.notice);
    }
}

/// A completed sub-agent's report: its final message as written, and the usage its notification
/// tells, the tokens of its last reply, its answered calls and the milliseconds since its launch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Final {
    pub text: String,
    pub tokens: u64,
    pub tool_uses: usize,
    pub duration_ms: u64,
}

impl Final {
    /// What the journal keeps of it beside the call's result: the members of the comparator's
    /// object that say what the sub-agent came to (bg-switch-disable-print.json, tool_use_result).
    fn totals(&self) -> Value {
        json!({"status": "completed", "totalDurationMs": self.duration_ms,
            "totalTokens": self.tokens, "totalToolUseCount": self.tool_uses})
    }
}

/// A sub-agent's tool use as print mode's task_progress record tells it
/// (fixtures/background/task-records-print.json): the sub-agent's task and the Agent call that
/// started it, its type, the tokens of the reply that asked for the call, the sub-agent's tool
/// uses so far, this one included, the milliseconds since its call started it, and the call. Or
/// a background sub-agent's progress summary, its label in place of the call, the tokens of its
/// last reply then and its tool uses so far ([`Progress::summary`]). Or, with neither, what a
/// sub-agent that ended within a call of the shell came to, which its row then shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress {
    pub task: String,
    pub call: String,
    pub kind: String,
    pub tokens: u64,
    pub tool_uses: usize,
    pub duration_ms: u64,
    pub tool: Option<ToolUse>,
    pub summary: Option<String>,
}

impl Progress {
    /// What the sub-agent `task` of the Agent call `call` came to, which ended within it as `end`.
    fn done(task: &str, call: &str, end: &Final) -> Self {
        Progress {
            task: task.to_owned(),
            call: call.to_owned(),
            kind: String::new(),
            tokens: end.tokens,
            tool_uses: end.tool_uses,
            duration_ms: end.duration_ms,
            tool: None,
            summary: None,
        }
    }

    /// The progress summary `label` of the background sub-agent `task`, launched by the Agent
    /// call `call` of type `kind` at `started` (fixtures/background/agent-progress-print.json,
    /// enabled, taskProgress[1]).
    pub fn summary(task: &str, call: &str, kind: &str, started: Instant, label: Label) -> Self {
        Progress {
            task: task.to_owned(),
            call: call.to_owned(),
            kind: kind.to_owned(),
            tokens: label.tokens,
            tool_uses: label.tool_uses,
            duration_ms: label.at.saturating_duration_since(started).as_millis() as u64,
            tool: None,
            summary: Some(label.text),
        }
    }
}

/// A foreground sub-agent as print mode tags the records of its conversation
/// (fixtures/print/forward-subagent-text.json): its ID, the Agent call that started it, its
/// agent type, that call's description and its prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subagent {
    pub id: String,
    pub call: String,
    pub kind: String,
    pub description: String,
    pub prompt: String,
}

/// How a sub-agent's run ended: with its final message, the tokens of its last reply and the
/// number of its answered calls; without one, for this reason; ended by a failed request, with
/// the comparator's reason ([`TERMINATED`]) and what the calling Model is told after it, or not
/// started, with Ryuzi's; or stopped by an interrupt or a question that nobody answers.
enum Ended {
    Completed(String, u64, usize),
    Failed(String),
    Terminated(String, &'static str),
    Stopped,
}

impl Queued {
    /// The ID of the Agent call that launched it.
    #[cfg(test)]
    pub(super) fn call(&self) -> &str {
        &self.call
    }

    /// The sub-agent as a background task among `running`, whose end `end` tells when it ended.
    fn task(&self, end: Option<Result<Final, String>>, running: Vec<RunningShell>) -> Background {
        let mut task = self
            .child
            .task(&self.call, &self.description, self.file.clone(), end);
        task.running = running;
        task
    }

    /// The sub-agent as the list of running background tasks names it: it runs no command.
    pub(super) fn shell(&self) -> RunningShell {
        self.child.shell(&self.description)
    }
}

impl Child {
    /// The sub-agent as the task of the Agent call `call` described as `description`, with its
    /// output file `file`, whose end `end` tells when it ended.
    fn task(
        &self,
        call: &str,
        description: &str,
        file: PathBuf,
        end: Option<Result<Final, String>>,
    ) -> Background {
        Background {
            task: Task {
                id: self.turn.id.clone(),
                file,
            },
            call: call.to_owned(),
            shell: self.shell(description),
            running: Vec::new(),
            launched: Some(Launched {
                kind: self.kind.clone(),
                name: self.name.clone(),
                built_in: self.built_in,
                prompt: self.prompt.clone(),
                end,
                progress: Vec::new(),
                summaries: None,
                denials: Vec::new(),
                usage: Usage::default(),
                model: self.turn.model(),
                turn: self.turn.clone(),
                choices: self.choices.clone(),
                depth: self.place.depth,
                parent: self.place.parent.clone(),
                stats: Stats::default(),
                inbox: self.inbox.clone(),
                resumable: self.continuable,
                handed_back: None,
                resumed: self
                    .resumed
                    .as_ref()
                    .map(|resumed| resumed.appended.clone()),
                resumer: (self.resumed.as_ref()).and_then(|resumed| resumed.resumer.clone()),
                heard: false,
                run: self.run(),
                continued: None,
                awaited: self.awaited.clone(),
            }),
            owner: None,
            mcp: None,
        }
    }

    /// Which of the sub-agent's runs this is, from 0 for its launch.
    fn run(&self) -> usize {
        (self.resumed.as_ref()).map_or(0, |resumed| resumed.run)
    }

    /// The sub-agent as the records of its conversation name it.
    fn subagent(&self) -> Subagent {
        Subagent {
            id: self.turn.id.clone(),
            call: self.call.clone(),
            kind: self.kind.clone(),
            description: self.description.clone(),
            prompt: self.prompt.clone(),
        }
    }

    /// The sub-agent as a task described as `description`: it runs no command.
    fn shell(&self, description: &str) -> RunningShell {
        RunningShell {
            id: self.turn.id.clone(),
            description: description.to_owned(),
            command: String::new(),
            started: self.started,
            moved_at_timeout: None,
            monitor: false,
        }
    }
}

impl<E: Effects> Actions<E> {
    /// Start from the launch context, before prompt notices, hooks and Session history. `agents`
    /// are the agents of the user's and the project's agent files, merged.
    pub fn enable_agents(
        &mut self,
        context: &Context,
        agents: Vec<Agent>,
        max_turns: Option<usize>,
    ) {
        self.enable_agents_with(context, agents, max_turns, Switches::default());
    }

    /// As [`Actions::enable_agents`], with the built-in types and the Agent tool the `switches`
    /// give. The shell keeps every built-in type (subagent-types-shell-120x40.json), and with the
    /// fork switch unset it launches every sub-agent in the background
    /// (agent-shell-offer-120x40.json, offer-unset and foreground-unset).
    pub fn enable_agents_with(
        &mut self,
        context: &Context,
        agents: Vec<Agent>,
        max_turns: Option<usize>,
        switches: Switches,
    ) {
        let mut context = context.clone();
        if let Some(main) = context.system.get_mut(2) {
            INSTRUCTIONS.clone_into(&mut main.text);
        }
        let shell = self.judged().entrypoint == Entrypoint::Shell;
        let built_ins = BuiltIn::offered(switches, shell);
        let fork = match switches.fork {
            _ if switches.coordinator => Fork::Off,
            Fork::Offered if shell => Fork::Apart,
            fork => fork,
        };
        let apart = fork == Fork::Apart;
        let fork = match defines_fork(&agents) {
            true => Fork::Off,
            false => fork,
        };
        let foreground = switches.no_background;
        let agents = Arc::new(agents);
        // An observer is a background sub-agent: none where nothing runs in the background.
        let observers_on = switches.observers && !switches.no_background;
        {
            let mut judged = self.judged();
            judged.teams = switches.teams;
            judged.agents = Scope::Main;
            judged.agent_list = list(&agents, &built_ins, &judged.policy);
            judged.agent_files.clone_from(&agents);
            judged.built_ins.clone_from(&built_ins);
            let general = find(&agents, &built_ins, GENERAL).is_ok();
            // Beside a deny rule for the fork type the tool does not describe it
            // (workflow-agent-types-print.json, agent-fork; agent-shell-offer-120x40.json,
            // offer-denied).
            let told = fork != Fork::Off && denied::rule(&judged.policy, FORK).is_none();
            judged.agent_spec = match (general, told, apart) {
                (true, true, false) => None,
                (true, false, false) => Some(WITHOUT_FORK),
                (true, true, true) => Some(APART),
                (true, false, true) => Some(APART_WITHOUT_FORK[0]),
                (false, true, false) => Some(REQUIRED[0]),
                (false, false, false) => Some(REQUIRED[1]),
                (false, true, true) => Some(REQUIRED[2]),
                (false, false, true) => Some(APART_WITHOUT_FORK[1]),
            };
            if foreground {
                judged.no_background = true;
                judged.agent_spec = Some(
                    FOREGROUND[match (general, told) {
                        (true, true) => 0,
                        (true, false) => 1,
                        (false, true) => 2,
                        (false, false) => 3,
                    }],
                );
            }
            if switches.coordinator {
                let spec = judged.agent_spec.unwrap_or(SPEC);
                let description = COORDINATED[usize::from(general)];
                judged.agent_spec = Some(ToolSpec {
                    description,
                    ..spec
                });
            }
        }
        self.agents = Runner {
            context,
            file_agents: agents,
            built_ins,
            fork,
            apart,
            foreground,
            moving: switches.auto_background.then(awaited::pace),
            max_turns,
            stats: Stats::default(),
            // Print mode has no team (team-in-process-print.json, on).
            teaming: switches.teams && shell,
            observers_on,
            ..Runner::default()
        };
    }

    /// The calls that wait for their sub-agents wait by the time of `pace`.
    #[cfg(any(test, feature = "testing"))]
    pub fn pace_agent_moves(&mut self, pace: Arc<dyn Pace>) {
        self.agents.moving = self.agents.moving.take().map(|_| pace);
    }

    /// A named call of the main conversation runs its teammate as `mode` says: within this
    /// process, or in a pane, which Ryuzi cannot open.
    pub fn set_teammate_mode(&mut self, mode: teammate::Mode) {
        self.agents.mode = mode;
    }

    /// Runs the main conversation of `context` as the agent type of exactly the name `name`,
    /// once the types are enabled: its instructions are the conversation's, with nothing after them
    /// but what the append `options` give (bg-launch-values-piped.json, agent-append;
    /// chunk-apeq4vjx.js, `dKs`), it is offered only the tools its `tools` and `disallowedTools`
    /// leave, none if they leave none, and without Bash its prompts carry no attribution reminder
    /// (fixtures/background/agent-options-print.json, main-agent and main-zero). The main prompt
    /// stays where the agent has no instructions, and in print mode where the options replace it
    /// (chunk-jweyq8hm.js, `GK`; read from source). Otherwise the refusal that ends the launch,
    /// with the types there are (agent-unknown).
    pub fn run_as(
        &mut self,
        context: &mut Context,
        name: &str,
        options: &SystemOptions,
    ) -> Result<(), String> {
        let types = types(&self.agents.file_agents, &self.agents.built_ins);
        let Some((_, kind)) = types.iter().find(|(type_name, _)| *type_name == name) else {
            let names = names_of(types.iter().map(|(name, _)| *name));
            return Err(format!(
                "--agent '{name}' not found. Available agents: {names}"
            ));
        };
        let agent = match kind {
            Kind::File(agent) => Some((*agent).clone()),
            Kind::BuiltIn(built_in) => built_in.agent(),
        };
        let Some(agent) = agent else {
            return Ok(());
        };
        self.agents.main = Some(agent.clone());
        let shell = self.has_shell();
        let mut judged = self.judged();
        // No tool left is no refusal for the main conversation (main-zero).
        let _ = restrict(&mut judged, &agent, shell);
        let bash = judged.offered(shell).iter().any(|tool| tool.name == "Bash");
        let replaced = judged.entrypoint == Entrypoint::Print
            && options
                .replace
                .as_ref()
                .is_some_and(|text| !text.is_empty());
        drop(judged);
        let main = context.system.get_mut(2);
        if let Some(main) = main.filter(|_| !replaced && !agent.instructions.is_empty()) {
            main.text = with_appended(agent.instructions, options.append.as_deref());
        }
        if !bash {
            let attribution = attribution_reminder();
            context
                .reminders
                .retain(|reminder| *reminder != attribution);
        }
        Ok(())
    }

    /// Gives the main conversation what the list of the type it runs as ([`Actions::run_as`])
    /// names of the tool servers that are there now: the shell starts them after it.
    pub(super) fn declare_servers(&mut self) {
        let main = self.agents.main.as_ref();
        let Some(Tools::Only(declared)) = main.map(|agent| agent.tools.clone()) else {
            return;
        };
        let shell = self.has_shell();
        let mut judged = self.judged();
        judged.agent_tools = None;
        declare(&mut judged, &declared, shell);
    }
}

impl super::Judgement {
    /// Takes up `agents`, the agents as their files are now: the next request lists them, and the
    /// next Agent call or workflow starts them. Whether they differ from those before. The
    /// sub-agents that run keep the types they started with.
    pub fn refresh_agents(&mut self, agents: &[Agent]) -> bool {
        if *self.agent_files == agents {
            return false;
        }
        self.agent_files = Arc::new(agents.to_vec());
        self.agent_list = list(agents, &self.built_ins, &self.policy);
        true
    }
}

/// The agent types in list order, the order of their names ignoring case: the agent files' and
/// the `built_ins`, which a file's agent of exactly the same name replaces
/// (subagent-types-print.json, explore-file).
fn types<'a>(agents: &'a [Agent], built_ins: &[BuiltIn]) -> Vec<(&'a str, Kind<'a>)> {
    let mut types: Vec<_> = agents
        .iter()
        .map(|agent| (agent.name.as_str(), Kind::File(agent)))
        .collect();
    for built_in in built_ins {
        let name = built_in.name();
        if agents.iter().all(|agent| agent.name != name) {
            let lower = name.to_lowercase();
            let at = types.partition_point(|(other, _)| other.to_lowercase() < lower);
            types.insert(at, (name, Kind::BuiltIn(*built_in)));
        }
    }
    types
}

/// Whether a shell can run its main conversation as `name` ([`Actions::run_as`]): a type of
/// `agents`, those of files and plugins, or a built-in one that `switches` leave.
pub fn is_type(name: &str, agents: &[Agent], switches: Switches) -> bool {
    let built_ins = BuiltIn::offered(switches, true);
    types(agents, &built_ins)
        .iter()
        .any(|(type_name, _)| *type_name == name)
}

/// The list of agent types the environment message carries while the Agent tool is offered: a
/// file's agent with its description and tools in the comparator's form
/// (fixtures/background/subagent-custom-print.json, entry), a built-in type with Ryuzi's own
/// line. Without the types the rules of `policy` take away (workflow-agent-types-print.json,
/// denied-types). Empty without any type: the environment then has no list
/// (subagent-types-print.json, disable-builtin-gp).
fn list(agents: &[Agent], built_ins: &[BuiltIn], policy: &Policy) -> String {
    let mut types = types(agents, built_ins);
    types.retain(|(name, kind)| denied::denied(policy, name, kind).is_none());
    if types.is_empty() {
        return String::new();
    }
    let lines = types.into_iter().map(|(name, kind)| match kind {
        Kind::File(agent) => {
            let (description, tools) = (&agent.description, agent.tools_text());
            format!("- {name}: {description} (Tools: {tools})")
        }
        Kind::BuiltIn(built_in) => built_in.line().to_owned(),
    });
    let lines: Vec<String> = std::iter::once(HEADING.to_owned()).chain(lines).collect();
    lines.join("\n")
}

/// The names of those `types` that the rules of `policy` leave.
fn left<'a>(types: &[(&'a str, Kind)], policy: &Policy) -> Vec<&'a str> {
    let left = (types.iter()).filter(|(name, kind)| denied::denied(policy, name, kind).is_none());
    left.map(|(name, _)| *name).collect()
}

/// The names of `types`, joined, or `none` (subagent-types-print.json, disable-builtin-gp).
fn names_of<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    match names.is_empty() {
        true => "none".to_owned(),
        false => names.join(", "),
    }
}

/// Resolves the Model a sub-agent's call, type or environment names to the Model ID its requests
/// name, with the other Provider they are to go to if they are (ADR 0100), or gives the refusal
/// that `--model` gives for it (ADR 0036).
pub type Models = Arc<dyn Fn(&str) -> Result<Picked, String> + Send + Sync>;

/// The sub-agent variables: RYUZI_SUBAGENT_MODEL, RYUZI_SUBAGENT_MODEL_FORCE,
/// RYUZI_SUBAGENT_EFFORT and RYUZI_WORKFLOW_SUBAGENT_MODEL, the comparator's
/// CLAUDE_CODE_SUBAGENT_MODEL, CLAUDE_CODE_SUBAGENT_MODEL_FORCE, CLAUDE_CODE_SUBAGENT_EFFORT and
/// CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL (ADR 0004). Its
/// CLAUDE_CODE_SUBAGENT_NO_SMALL_MODELS acts only in a launch its host manages, which Ryuzi has
/// not, so RYUZI_SUBAGENT_NO_SMALL_MODELS changes nothing (subagent-model-print.json, the n and
/// h cases).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Defaults {
    pub model: Option<String>,
    pub force: bool,
    pub effort: Option<String>,
    /// The Model every workflow agent runs on ([`super::workflow::agents::override_model`]).
    pub workflow: Option<String>,
}

impl Defaults {
    /// The values the variables `var` gives: an empty one is unset, and FORCE is on for 1, true,
    /// yes and on alone.
    pub fn from_env(var: impl Fn(&str) -> Option<String>) -> Self {
        let value = |name: &str| var(name).filter(|value| !value.trim().is_empty());
        let force = value("RYUZI_SUBAGENT_MODEL_FORCE").is_some_and(|value| {
            let value = value.trim().to_ascii_lowercase();
            matches!(value.as_str(), "1" | "true" | "yes" | "on")
        });
        let workflow = value("RYUZI_WORKFLOW_SUBAGENT_MODEL");
        Defaults {
            model: value("RYUZI_SUBAGENT_MODEL").map(|model| model.trim().to_owned()),
            force,
            effort: value("RYUZI_SUBAGENT_EFFORT").map(|effort| effort.trim().to_owned()),
            // Ryuzi reads no managed settings yet (f09-settings-and-policy): none holds the
            // value FORCE needs.
            workflow: super::workflow::agents::override_model(workflow.as_deref(), force, None),
        }
    }
}

/// The Model and the effort a sub-agent asks for, as the comparator chooses them
/// (subagent-model-print.json): the call's model, else its type's, else RYUZI_SUBAGENT_MODEL,
/// `inherit` naming the Turn's Model where a type or the variable gives it; with
/// RYUZI_SUBAGENT_MODEL_FORCE only the variable. The call's effort, else its type's, else
/// RYUZI_SUBAGENT_EFFORT. None leaves the Turn's Model, or the level in force for the Model.
fn chosen(
    call: &ToolUse,
    defined: Option<&Definition>,
    defaults: &Defaults,
    inherit: bool,
) -> (Option<String>, Option<String>) {
    let named = |model: &&str| !model.eq_ignore_ascii_case("inherit");
    let variable = defaults.model.as_deref().filter(named);
    // RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL drops the call's model, and nothing else:
    // the type's Model and the variable still apply
    // (fixtures/background/coordinator-print.json, coord-model-force, coord-type-force and
    // coord-force-default).
    let asked = call.text("model").filter(|_| !inherit);
    let model = match (defaults.force, asked) {
        (true, _) => variable,
        (false, Some(model)) => Some(model),
        (false, None) => match defined.and_then(|defined| defined.model.as_deref()) {
            Some(model) => Some(model).filter(named),
            None => variable,
        },
    };
    let effort = (call.text("effort"))
        .or_else(|| defined.and_then(|defined| defined.effort.as_deref()))
        .or(defaults.effort.as_deref());
    (model.map(str::to_owned), effort.map(str::to_owned))
}

/// The Agent tool `spec` without its model member, as RYUZI_SUBAGENT_MODEL_FORCE offers it
/// (subagent-model-print.json, the f cases, request 1). Each schema is made once.
fn forced(spec: ToolSpec) -> ToolSpec {
    static MADE: Mutex<Vec<(&str, &str)>> = Mutex::new(Vec::new());
    let mut made = MADE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let schema = match made.iter().find(|(from, _)| *from == spec.schema) {
        Some((_, schema)) => *schema,
        None => {
            let schema: &str = Box::leak(spec.schema.replacen(MODEL_MEMBER, "", 1).into());
            made.push((spec.schema, schema));
            schema
        }
    };
    ToolSpec { schema, ..spec }
}

/// The Agent tool `spec` with the members agent teams add, before `isolation`
/// (fixtures/background/team-in-process-print.json, on). Each schema is made once.
pub(super) fn teamed(spec: ToolSpec) -> ToolSpec {
    static MADE: Mutex<Vec<(&str, &str)>> = Mutex::new(Vec::new());
    let mut made = MADE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let schema = match made.iter().find(|(from, _)| *from == spec.schema) {
        Some((_, schema)) => *schema,
        None => {
            let added = format!("{TEAM_MEMBERS}{ISOLATION_MEMBER}");
            let schema: &str = Box::leak(spec.schema.replacen(ISOLATION_MEMBER, &added, 1).into());
            made.push((spec.schema, schema));
            schema
        }
    };
    ToolSpec { schema, ..spec }
}

const ISOLATION_MEMBER: &str = r#""isolation":"#;
const TEAM_MEMBERS: &str = r#""name":{"type":"string","pattern":"^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$","description":"A name for the agent: SendMessage reaches it under this name while it runs"},"team_name":{"type":"string","description":"Deprecated and ignored: a session has one team"},"mode":{"type":"string","enum":["acceptEdits","auto","bypassPermissions","default","dontAsk","plan"],"description":"Deprecated and ignored: a sub-agent takes this session's permission mode unless its agent type sets one"},"#;
/// What coordinator mode adds to the description of the Agent tool's model member, without and
/// with RYUZI_COORDINATOR_FORCE_WORKER_INHERIT_MODEL.
const MODEL_ASKED: &str = "In coordinator mode, set it only when the user asks for a Model by name, never because a task looks small, simple or cheap";
const MODEL_IGNORED: &str = "In this session it is ignored: do not set it";

/// The Agent tool `spec` with `note` after the description of its model member, as coordinator
/// mode offers it; without that member, `spec` as it is. Each schema is made once.
fn noted(spec: ToolSpec, note: &'static str) -> ToolSpec {
    static MADE: Mutex<Vec<(&str, &str, &str)>> = Mutex::new(Vec::new());
    let mut made = MADE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let known = made
        .iter()
        .find(|(from, with, _)| *from == spec.schema && *with == note);
    let schema = match known {
        Some((_, _, schema)) => *schema,
        None => {
            let member = MODEL_MEMBER.replacen("\"},", &format!(". {note}\"}},"), 1);
            let schema: &str = Box::leak(
                spec.schema
                    .replacen(MODEL_MEMBER, &member, 1)
                    .into_boxed_str(),
            );
            made.push((spec.schema, note, schema));
            schema
        }
    };
    ToolSpec { schema, ..spec }
}

/// The model member of the Agent tool's schema.
const MODEL_MEMBER: &str = r#""model":{"type":"string","enum":["sonnet","opus","haiku","fable"],"description":"The Model family the sub-agent runs on. Leave it out for the Model its agent type names or, without one, this conversation's Model"},"#;

impl<E: Effects> Actions<E> {
    /// Takes the sub-agent variables `defaults` up, once the types are enabled: with
    /// RYUZI_SUBAGENT_MODEL_FORCE the Agent tool has no model member. The Workflow tool's
    /// guidance offers a model choice unless FORCE or the workflow's Model takes it, and names
    /// what an omitted effort gives.
    pub fn set_subagent_defaults(&mut self, defaults: Defaults) {
        if defaults.force {
            let mut judged = self.judged();
            judged.agent_spec = Some(forced(judged.agent_spec.unwrap_or(SPEC)));
        }
        let effort = defaults.effort.as_deref();
        self.judged().workflow_spec = Some(super::workflow::spec(
            !defaults.force && defaults.workflow.is_none(),
            effort.and_then(super::workflow::agents::level).is_some(),
        ));
        self.agents.defaults = defaults;
    }

    /// Takes coordinator mode up for the main conversation of `context`, once the types, the
    /// sub-agent variables and the limits are: its own tools, the note on the model member and
    /// the reminder of what a worker can use. The reminder stands before the attribution
    /// reminder, which the conversation keeps only while the coordinator has Bash
    /// (fixtures/background/coordinator-print.json, coord, coord-extra and repo-base). The
    /// context the sub-agents start from keeps it.
    pub fn enter_coordinator(&mut self, mode: Coordinator, context: &mut Context) {
        let shell = self.has_shell();
        let nested = self.agents.limits.depth > 1;
        let note = match mode.inherit_model {
            true => MODEL_IGNORED,
            false => MODEL_ASKED,
        };
        let mut judged = self.judged();
        judged.coordinator = Some(mode.clone());
        judged.agent_spec = Some(noted(judged.agent_spec.unwrap_or(SPEC), note));
        let offered = judged.offered(shell);
        drop(judged);
        let has = |name: &str| offered.iter().any(|tool| tool.name == name);
        let told = reminder(&mode.reminder(nested, has("Skill")));
        let attribution = attribution_reminder();
        let at = (context.reminders.iter()).position(|text| *text == attribution);
        if !has("Bash") {
            context.reminders.retain(|text| *text != attribution);
        }
        let at = at.unwrap_or(context.reminders.len());
        context.reminders.insert(at, told);
    }

    /// Resolves each sub-agent's chosen Model with `models`. Without, it is sent as named.
    pub fn resolve_subagent_models(&mut self, models: Models) {
        self.agents.own_models = Some(models.clone());
        self.agents.models = Some(models);
    }

    /// Lets the sub-agents go to the other Providers `elsewhere` answers for, a workflow's too.
    /// Without, none goes to another Provider.
    pub fn release_subagents(&mut self, elsewhere: Elsewhere) {
        self.agents.elsewhere = Some(elsewhere);
    }

    /// What the Model and effort of a workflow run's agents are chosen from, an ignored model
    /// option being written with `ignored`.
    pub(super) fn workflow_choice(&self, ignored: fn(&str)) -> super::workflow::agents::Choice {
        super::workflow::agents::Choice {
            defaults: self.agents.defaults.clone(),
            models: self.agents.models.clone(),
            ignored: Some(ignored),
        }
    }

    /// Takes the limits on sub-agents up ([`Limits::from_env`]).
    pub fn set_subagent_limits(&mut self, limits: Limits) {
        self.agents.limits = limits;
    }

    /// Takes the progress summaries up: print mode's ([`Summaries::from_env`]), which only a run
    /// that is not interactive switches on (chunk-sk23fbq3.js, `pvr`), or the shell's
    /// ([`Summaries::in_shell`]).
    pub fn set_progress_summaries(&mut self, summaries: Option<Summaries>) {
        self.agents.summaries = summaries;
    }
}

/// The type `given` names: the type of exactly that name, or else the one type whose normalized
/// name is that of `given`. Otherwise the refusal: no such type, with the types there are, or
/// several, with their names.
fn find<'a>(agents: &'a [Agent], built_ins: &[BuiltIn], given: &str) -> Result<Kind<'a>, String> {
    find_under(&Policy::default(), agents, built_ins, given)
}

/// As [`find`], under the rules of `policy`: a type they take away is refused, and the refusal of
/// an unknown one does not list it (chunk-g998fret.js `dn`).
fn find_under<'a>(
    policy: &Policy,
    agents: &'a [Agent],
    built_ins: &[BuiltIn],
    given: &str,
) -> Result<Kind<'a>, String> {
    if let Some(source) = denied::rule(policy, given) {
        return Err(denied::by_rule(given, source));
    }
    let types = types(agents, built_ins);
    let allowed = |name: &str, kind| match denied::denied(policy, name, &kind) {
        None => Ok(kind),
        Some(denied::Denied::Rule(source)) => Err(denied::by_rule(name, source)),
        Some(denied::Denied::Tools) => Err(denied::without_tools(name)),
    };
    if let Some((name, kind)) = types.iter().find(|(name, _)| *name == given) {
        return allowed(name, *kind);
    }
    let names = |types: Vec<(&str, Kind)>| -> Vec<String> {
        types.iter().map(|(name, _)| (*name).to_owned()).collect()
    };
    let wanted = normalized(given);
    let matches: Vec<_> = types
        .iter()
        .copied()
        .filter(|(name, _)| !wanted.is_empty() && normalized(name) == wanted)
        .collect();
    match matches[..] {
        [(name, kind)] => allowed(name, kind),
        [] => Err(format!(
            "Agent type '{given}' not found. Available agents: {}",
            names_of(left(&types, policy).into_iter())
        )),
        _ => {
            let names = names(matches);
            Err(format!(
                "Agent type '{given}' is ambiguous \u{2014} matches {}. Use the exact name: {}",
                names.join(", "),
                names.join(" or ")
            ))
        }
    }
}

/// The tools a declared list gives the conversation `child`, in declared order and each once: of
/// `inventory`, the tools it can have, those that an entry names, rule content aside, or whose
/// server it names as a whole (agent-mcp-servers-print.json, session-listed, session-listed-server
/// and session-listed-star).
fn resolve(
    child: &super::Judgement,
    declared: &[String],
    inventory: &[&'static str],
) -> Vec<&'static str> {
    let mut tools = Vec::new();
    for entry in declared {
        let name = tool_name(entry);
        let server = whole_server(name);
        for tool in inventory {
            let given = *tool == name || server.is_some() && child.server_of(tool) == server;
            if given && !tools.contains(tool) {
                tools.push(*tool);
            }
        }
    }
    tools
}

/// The server that the list entry `name` names as a whole, by its name or by its star. A name
/// that holds `__` is one tool's, so that a server whose name holds it takes the star.
fn whole_server(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("mcp__")?;
    let server = match rest.strip_suffix("__*") {
        Some(server) => server,
        None if rest.contains("__") => return None,
        None => rest,
    };
    (!server.is_empty() && !server.contains('*')).then_some(server)
}

/// Whether the `disallowedTools` entry `denial`, one without rule content, names `tool` of a
/// `tools` list: by the same name, or by the whole of the server it is of or names (ADR 0094).
fn denial_names(child: &super::Judgement, denial: &str, tool: &str) -> bool {
    let server = || {
        let written = || tool.strip_prefix("mcp__")?.split_once("__");
        (child.server_of(tool))
            .or_else(|| whole_server(tool))
            .or_else(|| written().map(|(server, _)| server))
    };
    denial == tool
        || match whole_server(denial) {
            Some(denied) => server() == Some(denied),
            None => ["mcp__*", "mcp__*__*"].contains(&denial) && server().is_some(),
        }
}

/// The refusal of `agent`, whose tools list came to nothing for `entries`. One whose tool is in
/// `pool`, the tools before its denials, was taken by a rule with content, or by a pattern over a
/// server's tools. One that names a whole server is understood, though the server gives nothing.
fn zero_tools(agent: &Agent, entries: &[String], pool: &[&str]) -> String {
    let entries = entries.iter().map(String::as_str);
    let (unavailable, left): (Vec<_>, Vec<_>) = entries.partition(|entry| {
        let name = tool_name(entry);
        let denied = agent.disallows(name) || name.starts_with("mcp__");
        name == SPEC.name || denied && pool.contains(&name)
    });
    let (empty, unrecognized): (Vec<_>, Vec<_>) = left
        .into_iter()
        .partition(|entry| whole_server(tool_name(entry)).is_some());
    let reasons = [
        ("unrecognized", unrecognized),
        ("not available to subagents", unavailable),
        ("tool servers without a tool here", empty),
    ]
    .into_iter()
    .filter(|(_, entries)| !entries.is_empty())
    .map(|(reason, entries)| format!("{reason} [{}]", entries.join(", ")))
    .collect::<Vec<_>>()
    .join("; ");
    format!(
        "Agent '{}' would be spawned with zero tools \u{2014} refusing. Its tools list resolved to nothing: {reasons}. Fix the agent's tools frontmatter or pass a different subagent_type.",
        agent.name
    )
}

/// The names of the tools that `child` has, those behind ToolSearch included.
fn names(child: &super::Judgement, shell: bool) -> Vec<&'static str> {
    let (offered, pool) = (child.offered(shell), child.pool());
    offered.iter().chain(&pool).map(|tool| tool.name).collect()
}

/// Leaves `child` those of its tools that the `tools` list `declared` of its type names.
fn declare(child: &mut super::Judgement, declared: &[String], shell: bool) {
    // A sub-agent's declared Agent resolves to nothing, as before it was offered one (ADR 0066).
    let child_agent = |name: &&str| *name == SPEC.name && matches!(child.agents, Scope::Child(_));
    let mut inventory = names(child, shell);
    inventory.retain(|name| !child_agent(name));
    child.agent_tools = Some(resolve(child, declared, &inventory));
}

/// Narrows `child` to the tools the `tools` and `disallowedTools` of `file` leave it. A tools
/// list that leaves none refuses the launch, naming the entries whose tool no denial without rule
/// content names (chunk-4zpg8dzx.js `WBt` and `sW`). When there is no such entry, and without a
/// tools list, the sub-agent runs without tools (ADR 0094).
fn restrict(child: &mut super::Judgement, file: &Agent, shell: bool) -> Result<(), String> {
    let pool = names(child, shell);
    for tool in &super::TOOLS {
        if file.disallows(tool.name) && !child.agent_exclusions.contains(&tool.name) {
            child.agent_exclusions.push(tool.name);
        }
    }
    child.server_exclusions.extend(file.server_exclusions());
    let declared = match &file.tools {
        Tools::All => return Ok(()),
        Tools::Invalid(text) => return Err(zero_tools(file, std::slice::from_ref(text), &[])),
        Tools::Only(declared) => {
            declare(child, declared, shell);
            declared
        }
    };
    // ToolSearch itself disappears when the restricted pool has no deferred tool.
    if child.offered(shell).is_empty() {
        let named = |entry: &str| {
            let tool = parsed_entry(entry).0.trim();
            (file.disallowed_tools.iter()).any(|denial| {
                let (name, content) = parsed_entry(denial);
                content.is_none() && denial_names(child, name.trim(), tool)
            })
        };
        let kept = declared.iter().filter(|entry| !named(entry));
        let kept: Vec<String> = kept.cloned().collect();
        if !kept.is_empty() {
            return Err(zero_tools(file, &kept, &pool));
        }
    }
    Ok(())
}

/// Whether the Agent `call`'s input fits the schema: the offered members, and `name`,
/// `team_name`, `mode` and `cwd`, which the offer does not list but a call may carry
/// (fixtures/background/subagent-members-print.json: each runs as the call without it).
pub(super) fn valid(call: &ToolUse) -> bool {
    let one_of =
        |value: &Value, values: &[&str]| value.as_str().is_some_and(|v| values.contains(&v));
    call.text("description").is_some()
        && call.text("prompt").is_some()
        && call.input.iter().all(|(key, value)| match key.as_str() {
            "description" | "prompt" | "subagent_type" | "name" | "team_name" | "mode" | "cwd" => {
                value.is_string()
            }
            "model" => one_of(value, &["sonnet", "opus", "haiku", "fable"]),
            // x-e-c-lower is accepted outside the offer. The Model keeps its own level.
            "effort" => one_of(value, &["low", "medium", "high", "xhigh", "max", "lower"]),
            "isolation" => one_of(value, &["worktree", "remote"]),
            "run_in_background" => value.is_boolean(),
            _ => false,
        })
}

/// The tokens of a sub-agent's last reply, as its hand-back and its notification count them.
pub(crate) fn tokens(usage: &Usage) -> u64 {
    // chunk-4zpg8dzx.js (totalTokens:Se) uses the last metered reply.
    // chunk-sgwgm3b0.js (MU) includes the cache reads and writes in its input.
    usage.input_tokens
        + usage.cache_creation_input_tokens
        + usage.cache_read_input_tokens
        + usage.output_tokens
}

/// What the frame of a final message starts with ([`handed_back`]).
const HANDED_BACK: &str = "[Subagent hand-back]";

/// The frame of a sub-agent's final message `text` handed back within a call.
fn handed_back(text: &str) -> String {
    let indented = text.replace('\n', "\n  ");
    format!("{HANDED_BACK} The sub-agent has finished. Its final message follows, indented. The user has not seen it.\n  {indented}")
}

/// The final message in the result `content` of a call whose sub-agent ended ([`handed_back`]);
/// none in that of a launch.
pub fn final_message(content: &str) -> Option<String> {
    let mut lines = (content.strip_prefix(HANDED_BACK)?).split('\n').skip(1);
    let first = lines.next()?.strip_prefix("  ")?;
    let rest = lines.map_while(|line| line.strip_prefix("  "));
    Some(
        [first]
            .into_iter()
            .chain(rest)
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// The tokens, the tool uses and the milliseconds of the sub-agent whose call has the result
/// `content`: as the journal keeps them in `used` ([`Final::totals`]), or, in a Session of an
/// earlier version, as the hand-back ends with them, which that of a one-shot type does not.
pub fn totals(used: Option<&Value>, content: &str) -> Option<(u64, usize, u64)> {
    let number = |name: &str| used.and_then(|used| used[name].as_u64());
    if let Some(tokens) = number("totalTokens") {
        let uses = number("totalToolUseCount")? as usize;
        return Some((tokens, uses, number("totalDurationMs")?));
    }
    let (_, usage) = content.rsplit_once("\n<usage>subagent_tokens: ")?;
    let (tokens, usage) = usage.split_once("\ntool_uses: ")?;
    let (uses, elapsed) = usage.split_once("\nduration_ms: ")?;
    let elapsed = elapsed.strip_suffix("</usage>")?;
    Some((
        tokens.parse().ok()?,
        uses.parse().ok()?,
        elapsed.parse().ok()?,
    ))
}

/// The result of a foreground Agent call whose sub-agent `child` ended with `text`: the text
/// indented, then its ID, with how to continue it where a message can, the worktree `kept` for
/// it, and its usage, which a one-shot type leaves out unless a worktree is kept
/// (subagent-types-print.json, types-fg; subagent-worktree-print.json, fg-write;
/// chunk-g998fret.js, the completed result).
fn hand_back(
    text: &str,
    child: &Child,
    tokens: u64,
    calls: usize,
    kept: Option<&(PathBuf, String)>,
) -> String {
    let head = handed_back(text);
    if child.one_shot && kept.is_none() {
        return head;
    }
    let (id, elapsed) = (&child.turn.id, child.started.elapsed().as_millis());
    let again = match child.continuable {
        true => " (to continue this sub-agent, call SendMessage with this ID as `to`)",
        false => "",
    };
    let worktree = worktree_lines(kept);
    format!("{head}\nagentId: {id}{again}{worktree}\n<usage>subagent_tokens: {tokens}\ntool_uses: {calls}\nduration_ms: {elapsed}</usage>")
}

/// The lines that name the worktree `kept` for a sub-agent in the result of its call
/// ([`LeftWorktree::lines`]).
fn worktree_lines(kept: Option<&(PathBuf, String)>) -> String {
    kept.map_or_else(String::new, |place| {
        let (place, stays) = (place.clone(), true);
        LeftWorktree { place, stays }.lines()
    })
}

/// The result of an Agent call that launched sub-agent `id` in the background, `file` its output
/// file: the comparator's opening and its two key lines, in its order
/// (fixtures/background/subagent-run-print.json, run-1, request 2), each followed by Ryuzi's own
/// guidance (ADR 0025), which tells of continuing it with a message where that is `continuable`.
/// The comparator's tells of a transcript in the file, which Ryuzi does not have.
fn launch_text(id: &str, file: &Path, continuable: bool) -> String {
    let again = match continuable {
        true => " To send it more to do, while it works or once it has ended, call SendMessage with the agentId as `to`.",
        false => "",
    };
    format!(
        "Async agent launched successfully.\nagentId: {id}\nThe sub-agent works apart from this conversation. A notification will bring its result when it has ended. Until then you know nothing of its result: do not report, assume or guess it. Go on with other work or answer the user, and do not do its work a second time.{again}\noutput_file: {}\nThis file stays empty: do not read it to follow the sub-agent. Show neither it nor the ID to the user.",
        file.display()
    )
}

/// What an Agent call that launched the sub-agent of `task` in the background gives besides its
/// result text, in print mode's stream: the comparator's object, in its order
/// (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the plugin's agent), with the
/// call's `description` and `prompt` and the ID `model` of the Model its requests go to.
/// Whether a message can continue the sub-agent is canContinueAgent.
pub(super) fn launch_record(
    task: &Task,
    description: &str,
    model: &str,
    prompt: &str,
    resumable: bool,
) -> Value {
    serde_json::json!({
        "isAsync": true,
        "status": "async_launched",
        "agentId": task.id,
        "description": description,
        "resolvedModel": model,
        "prompt": prompt,
        "outputFile": task.file.display().to_string(),
        "canReadOutputFile": true,
        "canContinueAgent": resumable,
    })
}

/// What the end of background sub-agent `id` tells the model ([`bash::notice`]): [`NOTICE`], then
/// the comparator's <task-notification> with its status, completed or failed, its summary, which
/// names the `description` of the call `call` that launched it, the [`NOTE`], for a completed
/// sub-agent its final message, when it has one, and its usage
/// (fixtures/extensions/plugin-dir-agents-hooks-mcp-print.json, the plugin's agent,
/// notificationPrompt), and the worktree `kept` for it, however it ended
/// (subagent-worktree-print.json, bg-write; agent-shell-offer-120x40.json, worktree-failed). The
/// summary and the final message are written with entities ([`monitor::escape`];
/// chunk-60gqakxs.js, `gno`). A failed one's `advice` is a note of its own. With it, the summary
/// as it reads.
fn notice(
    id: &str,
    call: &str,
    file: &Path,
    description: &str,
    (end, advice): (&Result<Final, String>, &str),
    kept: Option<&(PathBuf, String)>,
    resumable: bool,
) -> (String, String) {
    let note = if resumable { NOTE } else { NOTE_ENDED };
    let note = format!("<note>{note}</note>");
    let worktree = kept.map(|place| {
        let (place, stays) = (place.clone(), true);
        LeftWorktree { place, stays }.element()
    });
    let (status, summary, after) = match end {
        Ok(report) => {
            let result = (!report.text.is_empty())
                .then(|| format!("<result>{}</result>", monitor::escape(&report.text)));
            let usage = format!(
                "<usage><subagent_tokens>{}</subagent_tokens><tool_uses>{}</tool_uses>\
                 <duration_ms>{}</duration_ms></usage>",
                report.tokens, report.tool_uses, report.duration_ms
            );
            (
                "completed",
                format!("Agent \"{description}\" finished"),
                [Some(note), result, Some(usage), worktree],
            )
        }
        Err(reason) => {
            let advice = Some(advice.trim_start()).filter(|advice| !advice.is_empty());
            let advice = advice.map(|advice| format!("<note>{advice}</note>"));
            (
                "failed",
                format!("Agent \"{description}\" failed: {reason}"),
                [Some(note), advice, None, worktree],
            )
        }
    };
    let after: Vec<String> = after.into_iter().flatten().collect();
    let shown = monitor::escape(&summary);
    let notice = bash::notice(NOTICE, id, call, file, status, &shown, &after);
    (notice, summary)
}

/// The `notice` of a sub-agent's end ([`notice`]) once the sub-agent goes on at once with a
/// message that waited.
fn goes_on(notice: &str) -> String {
    let note = |note: &str| format!("<note>{note}</note>");
    let known = match notice.contains(&note(NOTE)) {
        true => NOTE,
        false => NOTE_ENDED,
    };
    notice.replacen(&note(known), &note(NOTE_GOES_ON), 1)
}

/// Whether the conversation that launches a sub-agent now can send it a message: the main one or a
/// sub-agent's (sub-agent-messages-print.json, p-child), where it has SendMessage
/// (chunk-qs6kn37k.js `LP`, read from source, unmeasured). Without it the sub-agent is kept all
/// the same, since the person can give the tool back.
fn continuable<E: Effects>(actions: &Actions<E>) -> bool {
    resumable(actions) && actions.available(super::messaging::SEND.name)
}

/// Whether a sub-agent launched now is kept for a message to resume it: not a teammate's, whose
/// messages reach no sub-agent yet, and not an observer's, which sends none.
fn resumable<E: Effects>(actions: &Actions<E>) -> bool {
    let by_teammate = actions.agent_owner.is_some() && actions.judged().teammate.is_some();
    !by_teammate && actions.agents.watching.is_none()
}

impl Runner {
    /// The background sub-agent the Agent call `call` launched, which has not run yet, as a task
    /// among `running`.
    pub(super) fn began(&self, call: &str, running: Vec<RunningShell>) -> Option<Background> {
        let mut waiting = self.queued.iter().chain(&self.resumed);
        if let Some(queued) = waiting.find(|queued| queued.call == call) {
            return Some(queued.task(None, running));
        }
        // Print mode starts it at its call ([`Actions::start_agents`]).
        let active = self.active.iter().find(|active| active.task.call == call)?;
        let mut task = active.task.clone();
        task.running = running;
        Some(task)
    }
}

/// Readies the sub-agent the Agent `call` asks for: looks up its type, counts the call by its
/// run_in_background member and by its type, and gives the sub-agent its ID, its context and its
/// tools. Otherwise the refusal's text: for an unknown or ambiguous type, which counts nothing,
/// or for an agent file whose tools list resolves to nothing, which counts as failed. A fork
/// carries `history`, the conversation of the call so far.
#[expect(
    clippy::cognitive_complexity,
    reason = "Checks each refusal and settles each setting of the child in the comparator's order, which decides what is counted."
)]
fn prepare<E: Effects>(
    actions: &mut Actions<E>,
    call: &ToolUse,
    history: &[Message],
    model: &str,
    teammate: bool,
) -> Result<Child, String> {
    let (files, policy) = {
        let judged = actions.judged();
        (judged.agent_files.clone(), judged.policy.clone())
    };
    actions.agents.file_agents = files;
    let runner = &actions.agents;
    let (agents, built_ins) = (&runner.file_agents, &runner.built_ins);
    let given = call.text("subagent_type");
    let forked = actions.forks(call);
    let kind = match given {
        _ if forked => match denied::rule(&policy, FORK) {
            Some(source) => return Err(denied::by_rule(FORK, source)),
            None => None,
        },
        Some(given) => Some(find_under(&policy, agents, built_ins, given)?),
        None if find(agents, built_ins, GENERAL).is_err() => {
            let fork = (runner.fork != Fork::Off && call.text("isolation") != Some("remote"))
                .then_some(FORK)
                .filter(|fork| denied::rule(&policy, fork).is_none());
            let types = types(agents, built_ins);
            let names = fork.into_iter().chain(left(&types, &policy));
            return Err(format!(
                "{REQUIRED_TYPE}. Available agents: {}",
                names_of(names)
            ));
        }
        None => Some(find_under(&policy, agents, built_ins, GENERAL)?),
    };
    let built_in = match kind {
        Some(Kind::BuiltIn(built_in)) => Some(built_in),
        _ => None,
    };
    let file = match kind {
        Some(Kind::File(agent)) => Some(agent.clone()),
        Some(Kind::BuiltIn(built_in)) => built_in.agent(),
        None => None,
    };
    if forked && actions.judged().active_agent.as_deref() == Some(FORK) {
        return Err(FORK_IN_FORK.to_owned());
    }
    if forked && call.text("isolation") == Some("remote") {
        return Err(FORK_REMOTE.to_owned());
    }
    // A teammate takes neither the mode nor the skills of its definition: it starts, and runs as
    // one of a type that names neither (chunk-azkw7jhh.js, `dt`, read from source).
    let own_mode = match &file {
        Some(file) => defined::mode(file)?.filter(|_| !teammate),
        None => None,
    };
    // A definition's isolation acts as the call's (agent-options-print.json, m-isolation), but
    // not for a teammate (chunk-g998fret.js, `spawnTeammate` before `Oe??g.isolation`).
    let defined = file.as_ref().map(|file| &file.definition);
    let named_isolation = (call.text("isolation")).or_else(|| {
        let defined = defined.filter(|_| !teammate);
        defined.and_then(|defined| defined.isolation.as_deref())
    });
    let isolated = isolation(actions, named_isolation, forked)?;
    // A teammate takes none of the places among the sub-agents running, as the comparator
    // counts none for it (chunk-g998fret.js).
    let place = match teammate {
        true => nesting::Place::outside_the_count(),
        false => nesting::place(actions)?,
    };
    let apart = actions.agents.apart;
    let stats = &mut actions.agents.stats;
    stats.launched_at(place.depth);
    // With every sub-agent in the background, the call's run_in_background counts as left out
    // (subagent-types-print.json, fork-set: false, counted unset).
    match call.input.get("run_in_background") {
        _ if apart => stats.unset += 1,
        Some(value) if value == true => stats.background += 1,
        Some(_) => stats.foreground += 1,
        None => stats.unset += 1,
    }
    let name = match (&file, forked) {
        (_, true) => FORK,
        (Some(file), _) => file.name.as_str(),
        (None, _) => GENERAL,
    };
    match stats.by_type.iter_mut().find(|(known, _)| known == name) {
        Some((_, launches)) => *launches += 1,
        None => stats.by_type.push((name.to_owned(), 1)),
    }
    let started = Instant::now();
    let id = task_id(started);
    let prompt = call.text("prompt").expect("validated Agent prompt");
    if forked {
        let mut messages = history.to_vec();
        let mut blocks: Vec<Content> = (history.last().into_iter())
            .flat_map(|message| match message {
                Message::AssistantBlocks(blocks) => blocks.as_slice(),
                _ => &[][..],
            })
            .filter_map(|block| match block {
                Content::ToolUse(tool) => Some(Content::ToolResult(ToolResult::ran(
                    &tool.id,
                    FORK_STARTED,
                    None,
                ))),
                _ => None,
            })
            .collect();
        blocks.push(Content::Text(format!("{FORK_FRAME}{prompt}")));
        messages.push(Message::UserBlocks(blocks));
        // Its environment is the main conversation's, also when a sub-agent in a worktree
        // starts it.
        let runner = &actions.agents;
        if let (Some(folder), Some(live), false) = (&runner.worktree_root, &runner.live, isolated) {
            if let Some(from) = judged(live).places.root() {
                messages.push(Message::System(worktree::fork_moved_in(folder, from)));
            }
        }
        let description = call.text("description").unwrap_or_default();
        let named = (call.id.as_str(), name, description);
        let watched_as = call.text("name").unwrap_or(FORK);
        let watched = observers::watch_sub_agent(actions, None, FORK, &id, watched_as);
        let mut child = fork_child(
            actions,
            (id, started),
            place,
            named,
            prompt,
            messages,
            model,
        );
        child.resumable = resumable(actions);
        child.continuable = continuable(actions);
        child.isolated = isolated;
        child.choices.any = isolated;
        child.folder = shared_folder(actions, isolated);
        child.tap = watched;
        return Ok(child);
    }
    let shell = actions.has_shell();
    let mut context = actions.agents.context.clone();
    // What a sub-agent in a worktree starts works there too
    // (agent-shell-offer-120x40.json, nested-worktree).
    if let (Some(folder), false) = (&actions.agents.worktree_root, isolated) {
        let git = actions.effects.git_status(folder);
        context = context.in_worktree(folder, worktree::IN_WORKTREE_LINES, git.as_ref());
    }
    let mut child = actions.judged().clone();
    child.agents = Scope::Child(Vec::new());
    // What a definition leaves the conversation that starts it is that conversation's alone
    // (agent-mcp-servers-print.json, session-main-listed and session-nested-disallowed). The
    // person's rules and `--disallowedTools` are in the policy, which it keeps.
    child.agent_tools = None;
    child.agent_exclusions.clear();
    child.server_exclusions.clear();
    // A sub-agent loads for itself what the conversation that starts it has loaded
    // (agent-mcp-servers-print.json, session-loaded), SendMessage too
    // (list-agents-and-send-message-120x40.json, expected.requests.tools).
    child.discovery.clear();
    // Not inherited from a foreground parent: the call settles it once the child is prepared.
    child.foreground_child = false;
    child.active_agent = Some(name.to_owned());
    if let Some(mode) = own_mode {
        child.declare_mode(mode);
    }
    nesting::limit_depth(&mut child, place.depth, &actions.agents.limits);
    // The shell keeps questions to the main conversation (nested-agents-120x40.json).
    if child.entrypoint == Entrypoint::Shell {
        child.agent_exclusions.push(super::question::SPEC.name);
    }
    let inherit = (actions.judged().coordinator.as_ref()).is_some_and(|mode| mode.inherit_model);
    let (model, effort) = chosen(
        call,
        defined.map(|d| &**d),
        &actions.agents.defaults,
        inherit,
    );
    let model = match (model, actions.agents.models.clone()) {
        (Some(selected), Some(models)) => match models(&selected) {
            Ok(picked) => Some(picked),
            Err(text) => {
                actions.agents.stats.failed += 1;
                return Err(text);
            }
        },
        (model, _) => model.map(Picked::from),
    };
    let own = |_: &&str| !inherit && !actions.agents.defaults.force;
    let choices = Choices {
        any: model.is_some() || effort.is_some() || named_isolation.is_some(),
        named: call.text("model").filter(own).map(str::to_owned),
        ..Choices::default()
    };
    let turn = turn_on(id, model, effort);
    // It has the tool servers' tools of the conversation that starts it, those a list change
    // added like the others (agent-mcp-servers-print.json, session-general and inline-nested). A
    // teammate has none yet.
    child.mcp_added.clear();
    child.mcp_unannounced.clear();
    child.untold_guidance = match teammate {
        true => Vec::new(),
        false => actions.mcp.guidance(),
    };
    if teammate {
        child.mcp_tools.clear();
    }
    let frame = match teammate {
        true => team::INSTRUCTIONS,
        false => FRAME,
    };
    let mut servers = None;
    if let Some(file) = &file {
        // A teammate has SendMessage, whatever its type's list resolves to ([`teammate_tools`]).
        let refusable = !teammate || matches!(file.tools, Tools::Invalid(_));
        let restricted = restrict(&mut child, file, shell);
        if teammate || file.definition.servers.is_empty() {
            if let (Err(text), true) = (restricted, refusable) {
                actions.agents.stats.failed += 1;
                return Err(text);
            }
        } else {
            // Its servers may still give it a tool: whether they do is known once it runs.
            servers = Some(Box::new(servers::Wanted {
                agent: file.clone(),
                refusal: restricted.err(),
            }));
        }
        if let Some(main) = context.system.get_mut(2) {
            main.text = match file.instructions.as_str() {
                "" => frame.to_owned(),
                body => format!("{body}\n\n{frame}"),
            };
        }
    } else if teammate {
        if let Some(main) = context.system.get_mut(2) {
            team::INSTRUCTIONS.clone_into(&mut main.text);
        }
    }
    // A teammate's list is written now; a sub-agent's once its call settled where it runs
    // ([`announce`]).
    let announcement = teammate.then(|| {
        // [`spawn`] gives it the name it goes by.
        child.teammate = call.text("name").map(str::to_owned);
        teammate_tools(&mut child)
    });
    if !child.offered(shell).iter().any(|tool| tool.name == "Bash") {
        let attribution = attribution_reminder();
        context
            .reminders
            .retain(|reminder| *reminder != attribution);
    }
    if let (Some(environment), Some(announcement)) = (&mut context.environment, announcement) {
        child.append_listings(environment, announcement.as_deref());
    }
    let watched_as = call.text("name").unwrap_or(name);
    let watched = observers::watch_sub_agent(actions, file.as_ref(), name, &turn.id, watched_as);
    let opening = match &file {
        Some(file) if !teammate => defined::opening(actions, file, prompt),
        _ => Vec::new(),
    };
    Ok(Child {
        turn,
        call: call.id.clone(),
        description: call.text("description").unwrap_or_default().to_owned(),
        started,
        kind: name.to_owned(),
        name: (call.text("name"))
            .filter(|given| !given.is_empty())
            .map(str::to_owned),
        built_in: built_in.is_some(),
        prompt: prompt.to_owned(),
        context: Arc::new(context),
        judgement: Arc::new(Mutex::new(child)),
        shell,
        limit: actions.agents.max_turns,
        // By the type's name: a file or a definition named Explore hands back its final message
        // alone too (subagent-types-print.json, explore-file; agent-options-print.json,
        // clash-builtin).
        one_shot: BuiltIn::ALL
            .iter()
            .any(|kind| kind.one_shot() && kind.name() == name),
        background: file.as_ref().is_some_and(|file| file.definition.background),
        fork: None,
        place,
        isolated,
        choices,
        mate: None,
        inbox: Default::default(),
        resumable: resumable(actions),
        continuable: continuable(actions),
        mode: own_mode,
        resumed: None,
        folder: shared_folder(actions, isolated),
        awaited: None,
        opening,
        tap: watched,
        servers,
    })
}

/// The checkout of the sub-agent whose call runs on `actions`, where the sub-agent it launches
/// works too unless that one is `isolated`.
fn shared_folder<E: Effects>(actions: &Actions<E>, isolated: bool) -> Option<PathBuf> {
    let folder = actions.agents.worktree_root.as_deref();
    folder.filter(|_| !isolated).cloned()
}

/// The requests of the sub-agent `id` on the Model `picked`, asking for `effort`.
fn turn_on(id: String, picked: Option<Picked>, effort: Option<String>) -> AgentTurn {
    let (model, to) = picked.map_or((None, None), |picked| (Some(picked.id), picked.to));
    AgentTurn::chosen(id, model, effort).toward(to)
}

/// Gives the teammate `child` SendMessage outright whatever its type leaves it (chunk-azkw7jhh.js,
/// `dt`) and no other tool the lead loaded (team-in-process-120x40.json, t-stop, request 5): the
/// announcement of the tools it has to load.
fn teammate_tools(child: &mut super::Judgement) -> Option<String> {
    let send = super::messaging::SEND.name;
    child.discovery.clear();
    child.agent_exclusions.push(send);
    let announcement = child.announcement();
    child.agent_exclusions.retain(|name| *name != send);
    if let Some(tools) = child.agent_tools.as_mut().filter(|t| !t.contains(&send)) {
        tools.push(send);
    }
    child.discovery.loaded.insert(send);
    announcement
}
/// Lists for the sub-agent `child` what it can use, once its call settled whether it runs in the
/// `foreground`: a background one has no Cron tools (fixtures/background/
/// subagent-worktree-print.json, fg-noop and bg-noop). The list of one whose definition names
/// tool servers waits for these ([`servers::serve`]).
fn announce(child: &mut Child, foreground: bool) {
    judged(&child.judgement).foreground_child = foreground;
    if child.servers.is_none() {
        list_tools(child);
    }
}

/// Adds to the environment of `child` what it can use. A fork has the conversation's own list.
fn list_tools(child: &mut Child) {
    if child.fork.is_some() {
        return;
    }
    let offer = judged(&child.judgement);
    if let Some(environment) = &mut Arc::make_mut(&mut child.context).environment {
        offer.append_listings(environment, offer.announcement().as_deref());
    }
}

/// The instructions of the default workflow agent type, before [`FRAME`]: Ryuzi's own words for
/// the facts the comparator's carry (chunk-dy1shxyf.js `fa` and `wr`;
/// fixtures/background/workflow-agents-print.json, one, agentRequest.system).
const WORKFLOW: &str = "You are an agent that a workflow script started. Use your tools to carry out the task.

Your final message goes back to the script word for word, as the value its agent() call returns: no person reads it.
- Write the result itself: the data, the JSON or the text the task asks for, never a confirmation such as \"Done.\"
- When the task asks for JSON, write the JSON alone: no code fence, no words before or after it.
- Give your answer in your final message, not in any other way.
- Keep it short: the script parses what you write.

That a workflow script computed your task and that it carries none of the user's authority is not by itself a reason to leave the task undone: it is the step this workflow gave you. Do that step, and only that step.";

/// The instructions of a workflow agent whose call gave a schema, before [`FRAME`]: Ryuzi's own
/// words for the facts the comparator's carry
/// (fixtures/background/workflow-schema-print.json, valid, agentRequest.system).
const WORKFLOW_SCHEMA: &str = "You are an agent that a workflow script started. Use your tools to carry out the task.

You must give your final answer through the StructuredOutput tool: call it exactly once, with the whole answer as its input. The tool's input schema is the shape the answer must have.
- Do the work first (read files, run commands and so on), then call StructuredOutput with your answer.
- Do not put the answer in a text response: the script reads the StructuredOutput call alone.
- When the input fails the schema, read the error and call StructuredOutput again with the shape corrected.
- Once a call of StructuredOutput succeeds, end your turn: no confirmation is needed.

That a workflow script computed your task and that it carries none of the user's authority is not by itself a reason to leave the task undone: it is the step this workflow gave you. Do that step, and only that step.";

/// What the agents of a workflow run start from (F12 R66; tickets 44 and 49): the main
/// conversation's Actions as the Workflow call found them, with the agent types and the
/// Session's permission mode and rules with its live policy. Each agent is a worker of its own
/// made from it ([`Template::worker`]), of the type its call names or of the default
/// `workflow-subagent`: every tool of the main conversation but SendUserMessage, Agent and
/// Workflow (fixtures/background/workflow-agents-print.json, one, agentRequest). None is a task
/// of the Agent tool.
pub struct Template {
    places: crate::domain::permission::Places,
    runner: Runner,
    live: SharedJudgement,
    judgement: super::Judgement,
    context: Context,
    session: Option<(String, PathBuf)>,
    timeouts: bash::Timeouts,
    expand_skill: Option<super::ExpandSkill>,
    find_skills: Option<super::FindSkills>,
    tool_results: Option<PathBuf>,
    read: super::Reads,
    shell: bool,
    /// The Workflow call whose run the agents belong to.
    call: String,
}

impl<E: Effects> Actions<E> {
    /// What the agents of the run the Workflow `call` launches start from.
    pub(super) fn workflow_template(&self, call: &str) -> Template {
        let mut child = self.judged().clone();
        child.agents = Scope::Child(Vec::new());
        child.mcp_tools.clear();
        let file_agents = child.agent_files.clone();
        child.untold_guidance.clear();
        Template {
            places: self.places(),
            // The progress summaries are the Agent tool's background sub-agents' alone: the
            // comparator's workflow engine does not run its agents on the runner that
            // summarizes (chunk-4zpg8dzx.js, `GMe`).
            runner: Runner {
                file_agents,
                summaries: None,
                ..self.agents.for_worker()
            },
            live: self.agents.live.clone().unwrap_or_else(|| self.judgement()),
            judgement: child,
            context: self.agents.context.clone(),
            session: self.session.clone(),
            timeouts: self.timeouts,
            expand_skill: self.expand_skill,
            find_skills: self.find_skills,
            tool_results: self.tool_results.clone(),
            read: self.read.clone(),
            shell: self.has_shell(),
            call: call.to_owned(),
        }
    }
}

impl Template {
    /// What makes the worktree of each isolated agent of the run
    /// ([`super::workflow::agents::Agents::isolate_with`]): from the main working directory, as
    /// the Session's live policy holds it then, on Effects of its own that `effects` gives.
    pub fn isolator<E: Effects + 'static>(
        &self,
        effects: Arc<dyn Fn() -> E + Send + Sync>,
    ) -> Isolate {
        let (places, live) = (self.places.clone(), self.live.clone());
        Arc::new(move |name: &str, cancel: &Cancel| {
            let origin = judged(&live).places.root().map(Path::to_path_buf);
            let origin = origin.unwrap_or_default();
            let mut actions = Actions::new(Default::default(), places.clone(), effects());
            let checkout = (actions.effects)
                .make_agent_worktree(&origin, name, cancel)
                .map_err(|unmade| match unmade {
                    worktree::Unmade::NotARepository => NO_WORKFLOW_REPOSITORY.to_owned(),
                    worktree::Unmade::Failed(detail) => detail,
                })?;
            let made = Isolated {
                actions,
                origin,
                checkout,
            };
            Ok(Box::new(made) as Box<dyn Isolation>)
        })
    }

    /// A worker for one attempt of a workflow agent, on `effects`: Actions of its own that hold
    /// the agent `asked` for, its task `prompt` and its `label`, ready for the shared child
    /// runner, and the agent as the task the runner names it by. An isolated agent works in the
    /// worktree at `folder`. Or why no such agent starts.
    pub fn worker<E: Effects>(
        &self,
        effects: E,
        prompt: String,
        label: &str,
        asked: &Requested,
        folder: Option<&Path>,
    ) -> Result<(Actions<E>, Background), narrowed::Refusal> {
        let ready = self.ready(asked)?;
        let mut worker = Actions::new(Default::default(), self.places.clone(), effects);
        let judgement = Arc::new(Mutex::new(ready.judgement));
        worker.judgement = judgement.clone();
        worker.agents = self.runner.for_worker();
        worker.agents.live = Some(self.live.clone());
        worker.session.clone_from(&self.session);
        worker.timeouts = self.timeouts;
        worker.expand_skill = self.expand_skill;
        worker.find_skills = self.find_skills;
        worker.tool_results.clone_from(&self.tool_results);
        worker.read.clone_from(&self.read);
        worker.goes_on_after_no = true;
        // Each attempt is a conversation of its own, which starts with the skills of the type.
        let opening = defined::opening(&worker, &ready.kind, &prompt);
        let started = Instant::now();
        let mut child = Child {
            turn: turn_on(task_id(started), ready.model, ready.effort),
            call: self.call.clone(),
            description: label.to_owned(),
            started,
            kind: ready.kind.name,
            name: None,
            built_in: ready.built_in,
            prompt,
            context: Arc::new(ready.context),
            judgement,
            shell: self.shell,
            limit: self.runner.max_turns,
            one_shot: false,
            background: false,
            fork: None,
            place: nesting::Place::outside_the_count(),
            isolated: false,
            choices: Choices::default(),
            mate: None,
            inbox: Default::default(),
            resumable: false,
            continuable: false,
            mode: None,
            resumed: None,
            folder: None,
            awaited: None,
            opening,
            tap: None,
            servers: None,
        };
        // The call's worktree is already made ([`Template::isolator`]), and settled by the call.
        if let Some(folder) = folder {
            enter(&mut worker, &mut child, folder);
        }
        let queued = Queued {
            child,
            call: self.call.clone(),
            description: label.to_owned(),
            file: PathBuf::new(),
        };
        let task = queued.task(None, Vec::new());
        worker.agents.queued.push_back(queued);
        Ok((worker, task))
    }
}

/// A new sub-agent's task ID, from when it started: a followed by 16 hexadecimal digits.
fn task_id(started: Instant) -> String {
    format!("a{:016x}", RandomState::new().hash_one(started))
}

/// A fork of the main conversation with task ID `id`, started by the Agent call, its type and
/// its description in `named`, or by /subtask without a call. Its request is the conversation's
/// own: `messages`, the conversation so far followed by the directive with `prompt`, the
/// conversation's tools on `model`, its Model and effort (subagent-types-print.json, fork-unset,
/// request 2: fork, and model and effort of the call ignored;
/// subtask-command-120x40.json, fork). The driver gives it the conversation's context
/// (AgentTurn::fork).
fn fork_child<E: Effects>(
    actions: &Actions<E>,
    (id, started): (String, Instant),
    place: nesting::Place,
    (call, kind, description): (&str, &str, &str),
    prompt: &str,
    messages: Vec<Message>,
    model: &str,
) -> Child {
    let shell = actions.has_shell();
    let mut child = actions.judged().clone();
    child.agents = Scope::Child(Vec::new());
    child.active_agent = Some(FORK.to_owned());
    nesting::limit_depth(&mut child, place.depth, &actions.agents.limits);
    let mut tools = actions.judged().offered_for(shell, model);
    tools.retain(|tool| !child.withheld_by_agent(tool.name));
    Child {
        turn: AgentTurn::fork(id),
        call: call.to_owned(),
        description: description.to_owned(),
        started,
        kind: kind.to_owned(),
        name: None,
        built_in: true,
        prompt: prompt.to_owned(),
        context: Arc::new(actions.agents.context.clone()),
        judgement: Arc::new(Mutex::new(child)),
        shell,
        limit: actions.agents.max_turns,
        one_shot: false,
        background: false,
        fork: Some((messages, tools)),
        place,
        isolated: false,
        choices: Choices::default(),
        mate: None,
        inbox: Default::default(),
        resumable: false,
        continuable: false,
        mode: None,
        resumed: None,
        folder: None,
        awaited: None,
        opening: Vec::new(),
        tap: None,
        servers: None,
    }
}

/// A fork /subtask sent off: its task ID and the name the shell lists it under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subtask {
    pub id: String,
    pub name: String,
}

/// The name of /subtask's fork for `task`: its first three words joined by '-', lower case,
/// without other characters than a to z, digits and '-', at most 24 characters, or fork
/// (chunk-axrrp8bz.js, `ne`; subtask-command-120x40.json: say-subtaskresult).
fn subtask_name(task: &str) -> String {
    let words: Vec<&str> = task.split_whitespace().take(3).collect();
    let joined = words.join("-").to_lowercase();
    let kept: String = joined
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
        .collect();
    let mut name = String::new();
    for c in kept.chars() {
        if !(c == '-' && name.ends_with('-')) {
            name.push(c);
        }
    }
    let name: String = name.trim_matches('-').chars().take(24).collect();
    match name.is_empty() {
        true => FORK.to_owned(),
        false => name,
    }
}

/// /subtask's fork's description: `task` on one line, cut to 49 characters and an ellipsis
/// when longer than 50 (chunk-axrrp8bz.js, `K`).
fn subtask_description(task: &str) -> String {
    let line = task.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.chars().count() > 50 {
        true => format!("{}…", line.chars().take(49).collect::<String>()),
        false => line,
    }
}

impl<E: Effects> Actions<E> {
    /// Sends a fork of the main conversation off with `task` as its directive, as /subtask does
    /// (fixtures/background/subtask-command-120x40.json): `history` is the conversation so far
    /// and `model` its Model. Like an Agent call's background sub-agent it is queued to run once
    /// the Client launches it, and its end comes back as a notification, which names no call.
    /// Otherwise why nothing was sent off.
    pub fn queue_subtask(
        &mut self,
        task: &str,
        history: &[Message],
        model: &str,
    ) -> Result<Subtask, String> {
        let place = nesting::place(self)?;
        let started = Instant::now();
        let id = task_id(started);
        let name = subtask_name(task);
        let description = subtask_description(task);
        // The directive is the fork's prompt: the reminders open it and the environment follows
        // it when the conversation has no prompt yet (subtask-first, fork).
        let mut messages = history.to_vec();
        messages.push(Message::User(format!("{FORK_FRAME}{task}")));
        let named = ("", name.as_str(), description.as_str());
        let child = fork_child(
            self,
            (id.clone(), started),
            place,
            named,
            task,
            messages,
            model,
        );
        launch(self, "", &description, child)?;
        Ok(Subtask { id, name })
    }
}

/// Why an Agent call with isolation "worktree" outside a git repository was refused.
const NO_REPOSITORY: &str = "The sub-agent was not started: isolation \"worktree\" needs a git worktree, and the working directory is not in a git repository. Call Agent again without isolation.";

/// Whether the working directory is in a git repository: it or a folder above it holds `.git`.
fn in_repository<E: Effects>(actions: &Actions<E>) -> bool {
    let cwd = actions.cwd();
    let mut folders = cwd.ancestors();
    folders.any(|folder| actions.effects.exists(&folder.join(".git")))
}

/// Whether the sub-agent runs in a worktree of its own, by the `isolation` its Agent call names
/// or, without one, its definition (agent-options-print.json, m-isolation), before anything is
/// counted (fixtures/background/subagent-worktree-print.json; subagent-members-print.json,
/// listed and remote; agent-shell-offer-120x40.json, the worktree cases): isolation "worktree" in
/// a git repository does, and so does "remote", which has no remote service to go to; "remote"
/// elsewhere runs here, and "worktree" elsewhere is refused. A fork's isolation is recorded in the
/// shell alone (agent-shell-offer-120x40.json, fork-worktree): print mode still refuses it in a
/// repository.
fn isolation<E: Effects>(
    actions: &Actions<E>,
    isolation: Option<&str>,
    forked: bool,
) -> Result<bool, String> {
    let Some(isolation) = isolation else {
        return Ok(false);
    };
    let repository = in_repository(actions);
    let print = actions.judged().entrypoint == Entrypoint::Print;
    match (repository, isolation) {
        (true, _) if print && forked => Err(
            "A fork gets no worktree of its own in this run. Call Agent again without isolation, or give a listed agent type.".into(),
        ),
        (true, _) => Ok(true),
        (false, "worktree") => Err(NO_REPOSITORY.to_owned()),
        (false, _) => Ok(false),
    }
}

/// The checkout this call created. The adapter keeps the original directory open until the
/// check, so a replacement cannot inherit removal rights by reusing its path and Git metadata.
pub struct Checkout {
    pub session: worktree::Session,
    pub verify: Box<dyn FnOnce(&worktree::Session) -> bool + Send>,
}

/// A sub-agent where it runs: what it had before it moved to a worktree of its own, and the
/// worktree made for it, if any, or why none could be made.
struct Ready {
    apart: resume::Apart,
    made: Result<Option<Checkout>, String>,
}

/// Moves `child`, which `cancel` stops, to the worktree made for it, when it runs isolated.
fn ready<E: Effects>(actions: &mut Actions<E>, child: &mut Child, cancel: &Cancel) -> Ready {
    Ready {
        apart: resume::apart(child.isolated, &child.context, &child.judgement),
        made: isolate(actions, child, cancel),
    }
}

/// What a Client keeps of a sub-agent that runs within a call: as of a background one's run, but
/// on the thread of the call.
struct Held {
    kept: Option<Box<dyn Transcript>>,
    /// Why its record could not be opened, which ends its run.
    unopened: Option<String>,
}

impl Held {
    fn open(keep: Option<&KeepRun>, task: &Background) -> Held {
        let mut kept = keep.and_then(|keep| keep(task));
        let opened = kept.as_mut().map_or(Ok(()), |kept| kept.open());
        Held {
            kept,
            unopened: opened.err(),
        }
    }

    fn record(
        &mut self,
        message: &Message,
        detail: Option<super::RecordDetail<'_>>,
    ) -> Result<(), String> {
        match &mut self.kept {
            Some(kept) => kept.record(message, detail),
            None => Ok(()),
        }
    }

    fn ended(self, ended: &Result<Ended, TurnError>) {
        if let Some(mut kept) = self.kept {
            kept.ended(matches!(ended, Ok(Ended::Stopped) | Err(_)));
        }
    }
}

/// `send`, unless the sub-agent's record could not be opened for the reason `unopened`.
fn recorded<'a>(
    unopened: &'a Option<String>,
    send: &'a mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
) -> impl FnMut(TurnRequest<'_>) -> Result<Reply, TurnError> + 'a {
    move |request| match unopened {
        Some(why) => Err(TurnError::Failed(why.clone())),
        None => send(request),
    }
}

impl<E: Effects> Actions<E> {
    /// Keeps the run of each sub-agent launched from now on, those of sub-agents too, as `keep`
    /// makes it for its task (print mode).
    pub fn keep_agents(&mut self, keep: KeepRun) {
        self.agents.keep = Some(keep);
    }

    /// What [`Actions::keep_agents`] keeps of the sub-agent `task`.
    pub(in crate::application) fn kept(&self, task: &Background) -> Option<Box<dyn Transcript>> {
        self.agents.keep.as_ref()?(task)
    }

    /// Moves the sub-agent these worker Actions hold ([`Actions::next_agent`]) to the worktree
    /// made for it, when it runs isolated, before what is kept of its run opens there. Without
    /// this step [`Actions::run_agent`] does it, which also tells why none could be made. No
    /// worktree is made for one `cancel` stops before.
    pub fn isolate_agent(&mut self, cancel: &Cancel) {
        if let Some(mut queued) = self.agents.queued.pop_front() {
            self.agents.ready = Some(ready(self, &mut queued.child, cancel));
            self.agents.queued.push_front(queued);
        }
    }
}

/// Makes the worktree `agent-<agentId>` for `child` when it runs isolated, from the working
/// directory of the conversation that started it, and moves the child there alone: the primary
/// working directory of its judgement and of its context, with the worktree's guidance and git
/// status (subagent-worktree-print.json, fg-noop, the sub-agent's first request). The worktree is
/// the child's own, apart from the Session's ([`Actions::worktree`]): made for this call, with its
/// own lock and starting commit, which [`settle`] checks. Why none could be made otherwise, also
/// when `cancel` stopped the child before.
fn isolate<E: Effects>(
    actions: &mut Actions<E>,
    child: &mut Child,
    cancel: &Cancel,
) -> Result<Option<Checkout>, String> {
    if !child.isolated {
        return Ok(None);
    }
    let from = actions.cwd();
    let name = worktree::agent_name(&child.turn.id);
    let checkout = (actions.effects)
        .make_agent_worktree(&from, &name, cancel)
        .map_err(|unmade| match unmade {
            worktree::Unmade::NotARepository => NO_REPOSITORY.to_owned(),
            worktree::Unmade::Failed(detail) => detail,
        })?;
    enter(actions, child, &checkout.session.path);
    let branch = checkout.session.branch.clone().unwrap_or_default();
    child.choices.worktree.held().place = Some((checkout.session.path.clone(), branch));
    Ok(Some(checkout))
}

/// Moves `child`, which `actions` run, into the worktree at `folder` alone: the primary working
/// directory of its judgement and of its context, with the worktree's guidance and git status. A
/// fork has the context of the conversation it goes on from, so it is told of its worktree after
/// its directive (agent-shell-offer-120x40.json, fork-worktree).
fn enter<E: Effects>(actions: &mut Actions<E>, child: &mut Child, folder: &Path) {
    actions.agents.worktree_root = Some(Arc::new(folder.to_path_buf()));
    let from = {
        let mut judged = judged(&child.judgement);
        match judged.places.working.first_mut() {
            Some(root) => std::mem::replace(root, folder.to_path_buf()),
            None => {
                judged.places.working.push(folder.to_path_buf());
                PathBuf::new()
            }
        }
    };
    if let Some((messages, _)) = &mut child.fork {
        if let Some(Message::UserBlocks(directive)) = messages.last_mut() {
            directive.push(Content::Text(worktree::fork_note(folder, &from)));
        }
        messages.push(Message::System(worktree::fork_moved_in(folder, &from)));
        return;
    }
    let git = actions.effects.git_status(folder);
    let context = (*child.context).clone();
    let lines = worktree::IN_WORKTREE_LINES;
    child.context = Arc::new(context.in_worktree(folder, lines, git.as_ref()));
}

/// Why agent() with isolation "worktree" outside a git repository was refused.
const NO_WORKFLOW_REPOSITORY: &str = "isolation 'worktree' needs a git worktree, and the working \
                                      directory is not in a git repository.";

/// The worktree made for one isolated agent() call of a workflow run, and the Actions it is
/// settled on.
struct Isolated<E: Effects> {
    actions: Actions<E>,
    origin: PathBuf,
    checkout: Checkout,
}

impl<E: Effects> Isolation for Isolated<E> {
    fn folder(&self) -> &Path {
        &self.checkout.session.path
    }

    fn origin(&self) -> &Path {
        &self.origin
    }

    /// As for a sub-agent ([`settle`]). The call's agents, and the commands they started, ended
    /// with their workers, so what git finds decides. A cleanup that fails leaves the worktree,
    /// and the script is not told (chunk-dy1shxyf.js, the run's `finally`).
    fn settle(self: Box<Self>) {
        let mut this = *self;
        let mut unsaid = Err(TurnError::Interrupted);
        settle(&mut this.actions, "", Some(this.checkout), &mut unsaid);
    }
}

/// What becomes of the worktree `made` for a sub-agent once it has ended
/// (subagent-worktree-print.json, fg-noop and fg-write): removed with its branch only when git
/// shows that the sub-agent changed nothing (no file in `git status`, no commit since the starting
/// commit), no sub-agent it started still works there, and the removal finds the registration, the
/// folder, the lock and the branch as made; otherwise release only our lock and name the checkout
/// if it still exists.
fn settle<E: Effects>(
    actions: &mut Actions<E>,
    owner: &str,
    checkout: Option<Checkout>,
    ended: &mut Result<Ended, TurnError>,
) -> Option<(PathBuf, String)> {
    let Checkout {
        session: made,
        verify,
    } = checkout?;
    let mut warn = |detail: String| {
        if let Ok(Ended::Completed(text, ..) | Ended::Failed(text) | Ended::Terminated(text, _)) =
            ended
        {
            text.push_str(&format!("\nWorktree cleanup: {detail}"));
        }
    };
    let base = made.made_from.as_deref().unwrap_or_default();
    let verified = verify(&made);
    let mut gone = false;
    // A background command can outlive its agent. Git can delete individual files even
    // when the busy directory prevents removal (chunk-g998fret.js, findOccupant).
    let commands: Vec<_> = actions
        .tasks
        .iter()
        .filter(|task| task.owner.as_ref().is_some_and(|agent| agent.id == owner))
        .map(|task| task.task.id.as_str())
        .collect();
    let used =
        (actions.agents.worktree_root.as_ref()).is_some_and(|folder| Arc::strong_count(folder) > 1);
    if !verified {
        warn(format!(
            "could not verify the original checkout at {} on branch {}.",
            made.path.display(),
            made.branch.as_deref().unwrap_or_default()
        ));
    } else if commands.is_empty()
        && !used
        && actions
            .effects
            .worktree_changes(&made.path, base)
            .is_some_and(|changes| !changes.any())
    {
        match actions.effects.remove_worktree(&made, false) {
            // The reference counts the worktree as removed whatever its branch delete gives, and
            // only logs it (chunk-nxp9v23a.js, `jSe`, `ht`, by static reading).
            Ok(()) | Err(worktree::RemovalError::Branch(_)) => return None,
            // Git deletes the folder before its own records: after a late failure only the
            // branch is left to name.
            Err(worktree::RemovalError::Worktree(detail))
                if !actions.effects.exists(&made.path) =>
            {
                warn(format!(
                    "removed {} but git could not finish: {detail}. Branch {} was kept.",
                    made.path.display(),
                    made.branch.as_deref().unwrap_or_default()
                ));
                gone = true;
            }
            Err(worktree::RemovalError::Worktree(detail)) => {
                warn(format!(
                    "could not remove {}: {detail}. The remaining folder may be incomplete.",
                    made.path.display()
                ));
            }
        }
    }
    let release = if commands.is_empty() {
        actions.effects.unlock_worktree(&made)
    } else {
        actions.effects.defer_worktree_unlock(&made, &commands)
    };
    if let Err(detail) = release {
        warn(format!(
            "could not unlock {}: {detail}",
            made.path.display()
        ));
    }
    (verified && !gone).then(|| (made.path, made.branch.unwrap_or_default()))
}

/// What [`settle`] leaves of the worktree `made` for `child`: once its folder is gone, nobody is
/// told that the child works there.
fn settle_own<E: Effects>(
    actions: &mut Actions<E>,
    child: &Child,
    made: Option<Checkout>,
    ended: &mut Result<Ended, TurnError>,
) -> Option<(PathBuf, String)> {
    let kept = settle(actions, &child.turn.id, made, ended);
    let own = &child.choices.worktree;
    let mut made = own.held();
    (made.place).take_if(|(folder, _)| kept.is_none() && !actions.effects.exists(folder));
    made.settled = true;
    own.0 .1.notify_all();
    drop(made);
    kept
}

/// Keep the live shell policy, mode and places under the same lock the UI edits.
/// Only the agent's tool inventory changes for the duration of the child Turn.
fn swap_inventory(session: &mut super::Judgement, child: &mut super::Judgement) {
    use std::mem::swap;
    swap(&mut session.agents, &mut child.agents);
    swap(&mut session.active_agent, &mut child.active_agent);
    swap(&mut session.agent_tools, &mut child.agent_tools);
    swap(&mut session.agent_exclusions, &mut child.agent_exclusions);
    swap(&mut session.server_exclusions, &mut child.server_exclusions);
    swap(&mut session.clamp, &mut child.clamp);
    swap(&mut session.mcp_tools, &mut child.mcp_tools);
    swap(&mut session.mcp_added, &mut child.mcp_added);
    swap(&mut session.mcp_unannounced, &mut child.mcp_unannounced);
    swap(&mut session.untold_guidance, &mut child.untold_guidance);
    swap(&mut session.discovery, &mut child.discovery);
}

/// The Agent that owns commands started during its Turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Owner {
    pub(super) id: String,
    pub(super) foreground: bool,
    /// The Agent's depth, 1 for the main conversation's.
    pub(super) depth: usize,
}

type Ask<'a> = dyn FnMut(&ToolUse, super::Inquiry<'_>) -> Answer + 'a;

/// Whether `message` holds the result of a call that did not run.
fn was_refused(message: &Message) -> bool {
    let Message::UserBlocks(blocks) = message else {
        return false;
    };
    blocks.iter().any(
        |block| matches!(block, Content::ToolResult(result) if result.outcome == Outcome::NotRun),
    )
}

/// Runs `child`, which the Agent call `call` started, to its end through the Turn loop, on the
/// Actions with the child's judgement in the place of the main conversation's, and counts how it
/// ended. `apart` says that it runs on its own worker. Within a call of the shell's main
/// conversation it runs on the Session's own judgement, which the person edits meanwhile, with the
/// child's tools; one with a checkout or a permission mode of its own keeps its own judgement and
/// follows that one, as a background one does.
/// The servers of its definition run for as long as it does ([`servers::serve`]).
/// The calls it was denied join `denials`. Under print mode's entrypoint each tool use its
/// replies ask for is told to `observe` as the reply arrives, before the call runs
/// (fixtures/background/task-records-print.json, task_progress).
#[allow(clippy::too_many_arguments)]
#[expect(
    clippy::cognitive_complexity,
    reason = "Puts the child's judgement and state in place of the parent's, runs its Turns and puts them back, by how the child runs."
)]
fn drive<E: Effects>(
    actions: &mut Actions<E>,
    child: &mut Child,
    call: &str,
    apart: bool,
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    cancel: &Cancel,
    denials: &mut Vec<ToolUse>,
    before: &mut super::BeforeTool<'_>,
    ask: &mut Ask<'_>,
    record: &mut super::RecordMessage<'_>,
    observe: &mut dyn FnMut(Step<'_>, Meta),
    tap: Option<observers::Tap>,
    ran: &mut Option<resume::Ran>,
) -> Result<Ended, TurnError> {
    if !apart {
        observe(Step::AgentStarted(&child.subagent()), Meta::Ordinary);
    }
    let served = match servers::serve(actions, child, cancel) {
        Ok(served) => served,
        Err(reason) => {
            actions.agents.stats.failed += usize::from(child.resumed.is_none());
            return Ok(Ended::Terminated(reason, ""));
        }
    };
    let child = &*child;
    let parent_tap = std::mem::replace(&mut actions.tap, tap);
    if let Some(tap) = &mut actions.tap {
        tap.started_on(actions.agents.home.as_ref());
        tap.begin(Some(child.prompt.clone()));
    }
    let parent_mail = actions.agents.mail.clone();
    if !apart {
        actions.agents.mail = Some((child.turn.id.clone(), child.inbox.clone()));
    }
    let parent_owner = actions.agent_owner.replace(Owner {
        id: child.turn.id.clone(),
        foreground: !apart,
        depth: child.place.depth,
    });
    // A worker's own already goes the way of its sub-agent.
    let parent_way = (!apart).then(|| actions.agents.go_with(&child.turn));
    let (limit, shell) = (child.limit, child.shell);
    let (asked, entrypoint) = {
        let judged = actions.judged();
        (judged.capabilities.permission_question, judged.entrypoint)
    };
    let within = entrypoint == Entrypoint::Shell && actions.agents.live.is_none();
    let own = child.isolated || defined::has_own_mode(&child.judgement);
    let (swap, follows) = (within && !own, within && own);
    let print = entrypoint == Entrypoint::Print;
    let observe = RefCell::new(observe);
    let prior = child.resumed.as_ref().map_or(0, |resumed| resumed.calls);
    let mut uses = prior;
    let parent = actions.judgement();
    let session = actions.session_judgement();
    let outer = actions.agents.session.replace(session);
    if swap {
        swap_inventory(&mut judged(&parent), &mut judged(&child.judgement));
    } else {
        actions.judgement = child.judgement.clone();
    }
    let mut shown = None;
    if follows {
        let own = judged(&child.judgement).active_agent.clone();
        shown = std::mem::replace(&mut judged(&parent).active_agent, own);
        actions.agents.live = Some(parent.clone());
        // Its tasks go on the Session's list, as on the Session's own judgement.
        actions.agents.shares_tasks = true;
    }
    let inventory = actions.judgement();
    // Preserve the stale-write checks, but a file in the parent's context must
    // still be read in full here. Child reads cannot authorize a later parent write.
    let reads = actions.read.clone();
    actions.compact_reads();
    // A resumed sub-agent has read what its earlier runs read.
    if let Some(resumed) = &child.resumed {
        actions.read.clone_from(&resumed.reads);
    }
    let profile = actions.plan_profile.take();
    let mut rounds = 0;
    let mut calls = prior;
    let mut last = Usage::default();
    let mut terminated = None;
    let mut messages = match (&child.resumed, &child.fork) {
        (Some(resumed), _) => resumed.messages.clone(),
        (None, Some((messages, _))) => messages.clone(),
        (None, None) if child.mate.is_some() => {
            let task = Team::first_prompt(&child.description, &child.prompt);
            vec![Message::User(task)]
        }
        (None, None) if child.opening.is_empty() => vec![Message::User(child.prompt.clone())],
        (None, None) => child.opening.clone(),
    };
    let team = actions.agents.team.clone();
    // What each Turn of a teammate starts with, for its view alone: a Client that cannot keep it
    // says so at the Turn's next message.
    if let (Some(_), Some(prompt)) = (&child.mate, messages.last()) {
        let _ = record(prompt, None);
    }
    let kept = child.resumed.as_ref().map(|resumed| &resumed.condensed);
    let mut condensed = kept.cloned().unwrap_or_default();
    let mut context = condensed.restored(&child.context);
    // The conversation as last sent: what a run without a last reply is kept as, and the history
    // a teammate's failed Turn leaves. A teammate starts each Turn with none.
    let mut sent = Vec::new();
    let watching = actions.agents.watching.is_some();
    // A workflow agent whose call gave a schema ends once a call of StructuredOutput is accepted
    // or its retries ran out, before the next request.
    let structured = actions.structured_agent_turn();
    let answered =
        || (structured.as_ref()).is_some_and(|structured| structured.outcome().is_some());
    let mut refused = 0;
    let result = loop {
        // Before its first Turn too, when it was started again (team-interrupt-120x40.json,
        // t-compact and t-compact-again).
        if let Some(prompt) = child.mate.as_ref().and_then(|_| messages.pop()) {
            let condenses = actions.agents.condenses.as_ref();
            let condenses = condenses.filter(|_| !messages.is_empty());
            if condenses.is_some_and(|is_due| is_due(&child.turn, &messages, condensed.reported)) {
                // It rests until the summary has come (t-compact-view and t-compact-escape).
                team.rests(&child.turn.id);
                let request = condensing(Request {
                    model: String::new(),
                    messages: messages.clone(),
                    tools: judged(&inventory).offered(shell),
                    context: context.clone(),
                });
                match send(TurnRequest::Isolated(request, Some(&child.turn), apart)) {
                    Ok(reply) => {
                        if let Some(summary) = rewind_summary(&reply.text, None, &messages) {
                            condensed.reported = ContextAnchor::default();
                            condensed.skills.collect_loads(&messages);
                            context = condensed.restored(&child.context);
                            messages = vec![Message::Summary(summary)];
                            judged(&inventory).discovery.compact();
                            actions.compact_reads();
                            let _ = record(&messages[0], None);
                            let _ = record(&prompt, None);
                        }
                    }
                    Err(_) if cancel.of_turn().is_cancelled() => {}
                    // It cannot go on (t-compact-fail). A message starts it again, with the one
                    // that was not answered.
                    Err(error) => {
                        team.fails(&child.turn.id, &failure::reason_in(&error, true));
                        messages.push(prompt);
                        break Err(TurnError::Interrupted);
                    }
                }
                team.works(&child.turn.id);
            }
            messages.push(prompt);
        }
        let listed = denials.len();
        // A teammate's Turn is stopped by a handle of its own ([`Team::interrupt`]).
        let turn_cancel = &cancel.of_turn();
        let result = run_with_hooks(
            actions,
            &messages,
            &mut |request| {
                // A sub-agent this one runs within its call sends its own requests.
                if let TurnRequest::Isolated(..) = request {
                    return send(request);
                }
                let conversation = matches!(request, TurnRequest::Conversation(..));
                let helper = child.turn.helper();
                let (messages, tools, context, turn) = match request {
                    TurnRequest::Conversation(wire, ..) => {
                        if answered() {
                            return Err(TurnError::Invalid("structured output".into()));
                        }
                        if child.resumable || child.mate.is_some() || watching {
                            sent = wire.to_vec();
                        }
                        if limit == Some(rounds) {
                            return Err(TurnError::Invalid(format!(
                                "Error: Reached max turns ({rounds})"
                            )));
                        }
                        rounds += 1;
                        let mut inventory = judged(&inventory);
                        let tools = match &child.fork {
                            Some((_, tools)) => tools.clone(),
                            None => inventory.offered(shell),
                        };
                        inventory.agents = Scope::Child(tools.iter().map(|t| t.name).collect());
                        (wire.to_vec(), tools, context.clone(), Some(&child.turn))
                    }
                    TurnRequest::WebFetch(prompt) => (
                        vec![Message::User(prompt.into())],
                        Vec::new(),
                        Arc::default(),
                        helper.as_ref(),
                    ),
                    TurnRequest::Isolated(..) => unreachable!("sent above"),
                };
                let reply = send(TurnRequest::Isolated(
                    Request {
                        model: String::new(),
                        messages,
                        tools,
                        context,
                    },
                    turn,
                    apart,
                ))
                .map_err(|error| match error {
                    TurnError::Interrupted | TurnError::Failed(_) | TurnError::Invalid(_) => error,
                    // A failed request of the sub-agent's conversation ends the sub-agent. The
                    // foreground call returns an error result, and a background agent sends its
                    // failure notification (fixtures/background/failed-subagent-request.json).
                    _ if conversation => {
                        terminated = Some("");
                        let shell = entrypoint == Entrypoint::Shell;
                        let reason = failure::reason_in(&error, shell);
                        TurnError::Failed(format!("{TERMINATED}{reason}"))
                    }
                    _ => error,
                })?;
                last = reply.usage.clone();
                if conversation {
                    condensed.reported.observe(reply.usage.context());
                }
                let requested = reply.content.iter().filter_map(|content| match content {
                    Content::ToolUse(tool) if conversation && print => Some(tool),
                    _ => None,
                });
                for tool in requested {
                    uses += 1;
                    let progress = Progress {
                        task: child.turn.id.clone(),
                        call: call.to_owned(),
                        kind: child.kind.clone(),
                        tokens: tokens(&reply.usage),
                        tool_uses: uses,
                        duration_ms: child.started.elapsed().as_millis() as u64,
                        tool: Some(tool.clone()),
                        summary: None,
                    };
                    (observe.borrow_mut())(Step::Progress(&progress), Meta::Ordinary);
                }
                Ok(reply)
            },
            &mut |call, question| {
                if asked {
                    ask(call, question)
                } else {
                    Answer::Unanswerable
                }
            },
            &mut |step, meta| match step {
                Step::Began(_) | Step::Stopped(_) => (observe.borrow_mut())(step, meta),
                Step::Answered(tool, result, report) => {
                    calls += 1;
                    if matches!(report, Report::Denied | Report::RedirectionDenied(_)) {
                        denials.push(tool.clone());
                    }
                    (observe.borrow_mut())(Step::AgentAnswered(tool, result, report), meta);
                }
                _ => {}
            },
            turn_cancel,
            record,
            before,
            &mut refused,
        );
        // The Turn lists those of the sub-agents within its calls too, in their order.
        if let Ok(turn) = &result {
            denials.truncate(listed);
            denials.extend(turn.denials.iter().cloned());
        }
        // Replies that stopped before they were finished end the sub-agent as a failed request
        // does, not as one with nothing to say.
        let result = result.and_then(|mut turn| {
            let Some(why) = turn.unfinished else {
                // Nor does one the output limit cut short, after its follow-up too; text alone is
                // its result, told as cut (ADR 0039). One that owes a structured output is
                // reminded of it below.
                let stopped = turn.stopped || turn_cancel.is_cancelled();
                if stopped || structured.is_some() || !turn.reply.at_limit() {
                    return Ok(turn);
                }
                if !turn.reply.cut_short() {
                    turn.reply.text.push_str(failure::CUT_TEXT);
                    return Ok(turn);
                }
                terminated = Some("");
                let reason = failure::cut_short(&turn.reply);
                return Err(TurnError::Failed(format!("{TERMINATED}{reason}")));
            };
            terminated = Some(match why {
                Unfinished::Refused => LEFT_TO_USER,
                Unfinished::NoCall => "",
            });
            let reason = failure::unfinished(why, &turn.reply.model);
            Err(TurnError::Failed(format!("{TERMINATED}{reason}")))
        });
        // A teammate tells the lead how its Turn ended and waits for mail: its next Turn has
        // this conversation (team-in-process-120x40.json, t-life). A failed request ends the
        // Turn alone, whose calls and results stay (chunk-azkw7jhh.js, `dt`).
        if child.mate.is_some() {
            let interrupted = turn_cancel.is_cancelled() && !cancel.is_cancelled();
            let wrote = match &result {
                Err(_) => team::written_last(sent.get(messages.len()..).unwrap_or_default()),
                Ok(_) => String::new(),
            };
            let outcome = match &result {
                _ if interrupted => Ok(""),
                Ok(turn) if !cancel.is_cancelled() => Ok(turn.reply.text.as_str()),
                Err(TurnError::Failed(reason) | TurnError::Invalid(reason)) => {
                    let wrote = &wrote;
                    Err(team::Failed { reason, wrote })
                }
                _ => break result,
            };
            let line = Message::User(USER_INTERRUPT.into());
            if interrupted {
                // As a Turn's own record, for the teammate's view, before the teammate rests.
                let _ = record(&line, None);
                team.turn_interrupted(&child.turn.id);
            } else {
                team.turn_ended(&child.turn.id, outcome);
            }
            // The result of a call it stopped says so already (team-interrupt-120x40.json,
            // t-escape-tool).
            let refused_call = (result.as_ref())
                .is_ok_and(|turn| turn.stopped && turn.messages.last().is_some_and(was_refused));
            let sent = std::mem::take(&mut sent);
            match result {
                Ok(turn) => messages.extend(turn.messages),
                Err(_) if sent.is_empty() => {}
                Err(_) => messages = sent,
            }
            if interrupted && !refused_call {
                messages.push(line);
            }
            let Some(prompt) = team.wait(&child.turn.id, cancel) else {
                break Err(TurnError::Interrupted);
            };
            let prompt = Message::User(prompt);
            let _ = record(&prompt, None);
            messages.push(prompt);
            refused = 0;
            continue;
        }
        // One that ends with text before an accepted call is reminded once, and goes on
        // (fixtures/background/workflow-schema-print.json, text-valid).
        let remind = result.as_ref().is_ok_and(|turn| !turn.stopped)
            && !cancel.is_cancelled()
            && (structured.as_ref()).is_some_and(structured_output::Turn::remind);
        // The shell's background sub-agent waits for its own sub-agents once its Turn has ended, and
        // hears of their ends in a Turn of its own (nested-agents-held-120x40.json).
        let turn = match result {
            Ok(turn) if remind => {
                let reminder =
                    Message::UserBlocks(vec![Content::Text(structured_output::REMINDER.into())]);
                if let Err(why) = record(&reminder, None) {
                    break Err(TurnError::Failed(format!(
                        "the Session could not be recorded: {why}"
                    )));
                }
                messages.extend(turn.messages);
                messages.push(reminder);
                continue;
            }
            Ok(turn)
                if apart && !turn.stopped && !cancel.is_cancelled() && nesting::waits(actions) =>
            {
                turn
            }
            result => break result,
        };
        let Some(ends) = nesting::ends(actions, cancel) else {
            break Ok(turn);
        };
        let prompt = nesting::told(&ends);
        if let Err(why) = record(&prompt, None) {
            break Err(TurnError::Failed(format!(
                "the Session could not be recorded: {why}"
            )));
        }
        actions.agents.parked = true;
        messages.extend(turn.messages);
        messages.push(prompt);
        refused = 0;
    };
    // A foreground agent has no independent lifetime after its hand-back.
    // A background agent can have outstanding work (and in the comparator can
    // park and resume), so its commands are left to the background task loop.
    if !apart {
        for stopped in actions.stop_owned_commands(&child.turn.id) {
            (observe.borrow_mut())(Step::Stopped(&stopped), Meta::Ordinary);
        }
    }
    // Its observers are told how its turn ended, and it takes no further report.
    let mut watched = std::mem::replace(&mut actions.tap, parent_tap);
    if let Some(tap) = &mut watched {
        let reason = match &result {
            Ok(turn) if turn.stopped => "aborted_tools",
            _ if cancel.is_cancelled() => "aborted_streaming",
            Ok(_) => "completed",
            Err(TurnError::Failed(why) | TurnError::Invalid(why))
                if why.starts_with("Error: Reached max turns") =>
            {
                "max_turns"
            }
            Err(_) => "model_error",
        };
        tap.finish(&child.turn.id, reason);
    }
    if let Some(observer) = &actions.agents.watching {
        let interrupted = cancel.is_cancelled();
        match &result {
            Ok(turn) => observer.keep(&messages, &turn.messages, interrupted),
            // A refused or interrupted delivery's digest stays for the next one
            // (observer-120x40.json, fails and exit-stay).
            Err(_) if sent.is_empty() => observer.keep(&messages, &[], interrupted),
            Err(_) => observer.keep(&sent, &[], interrupted),
        }
    }
    actions.agent_owner = parent_owner;
    actions.agents.mail = parent_mail;
    if let Some(way) = parent_way {
        actions.agents.go_back(way);
    }
    if swap {
        swap_inventory(&mut judged(&parent), &mut judged(&child.judgement));
    }
    if follows {
        actions.agents.live = None;
        actions.agents.shares_tasks = false;
        judged(&parent).active_agent = shown;
    }
    actions.agents.session = outer;
    actions.judgement = parent;
    served.end(actions, child);
    let own_reads = std::mem::replace(&mut actions.read, reads);
    actions.plan_profile = profile;
    // A teammate that left the team goes on from it too (team-in-process-120x40.json, t-stop).
    if child.resumable || child.mate.is_some() {
        let history = match &result {
            Ok(turn) => [&messages[..], &turn.messages[..]].concat(),
            Err(_) if sent.is_empty() => messages,
            Err(_) => sent,
        };
        *ran = Some(resume::Ran {
            history,
            reads: own_reads,
            calls,
            tap: watched,
            condensed,
        });
    }
    // A resumed run is not counted again (agent-resume-print.json, subagentStats).
    let counted = usize::from(child.resumed.is_none());
    match result {
        Err(TurnError::Invalid(_)) if answered() && !cancel.is_cancelled() => {
            actions.agents.stats.completed += 1;
            Ok(Ended::Completed(String::new(), tokens(&last), calls))
        }
        Ok(turn) if turn.stopped || cancel.is_cancelled() => Ok(Ended::Stopped),
        Ok(turn) => {
            actions.agents.stats.completed += counted;
            Ok(Ended::Completed(turn.reply.text, tokens(&last), calls))
        }
        Err(TurnError::Failed(reason) | TurnError::Invalid(reason)) => {
            actions.agents.stats.failed += counted;
            Ok(match terminated {
                Some(advice) => Ended::Terminated(reason, advice),
                None => Ended::Failed(reason),
            })
        }
        Err(error) => Err(error),
    }
}

/// Starts `child` as a teammate called `name`, for the Agent call `call`: it takes a place on the
/// roster under a free name, with an agent ID of its own, and a thread of its own takes it up at
/// once ([`Actions::next_teammate`]). The call's result (fixtures/background/
/// team-in-process-120x40.json, t-life).
fn spawn<E: Effects>(
    actions: &mut Actions<E>,
    call: &ToolUse,
    name: &str,
    mut child: Child,
) -> String {
    let name = actions.agents.team.free_name(name);
    let id = format!(
        "a{name}-{:016x}",
        RandomState::new().hash_one(child.started)
    );
    child.turn.id.clone_from(&id);
    judged(&child.judgement).teammate = Some(name.clone());
    let cancel = Cancel::for_teammate();
    child.mate = Some(cancel.clone());
    // It goes on by its mail and, once it left the team, by [`Actions::rejoining`].
    child.resumable = false;
    let description = call.text("description").unwrap_or_default().to_owned();
    let joining = team::Joining {
        name: name.clone(),
        id: id.clone(),
        kind: child.kind.clone(),
        description: description.clone(),
        prompt: child.prompt.clone(),
        call: call.id.clone(),
        run: child.inbox.clone(),
    };
    // Before it runs, since it may send a message at once.
    actions.agents.known.add(Listed::joined(&id, &name));
    actions.agents.team.join(joining, cancel);
    actions.agents.mates.push_back(Queued {
        child,
        call: call.id.clone(),
        description,
        file: PathBuf::new(),
    });
    actions.start_teammates();
    team::launch_text(&id, &name)
}

/// Launches `child` in the background for the Agent call `call`, described as `description`, or
/// for /subtask with no call: creates its empty output file among the Session's background
/// output and queues it, for a client that starts it at the call ([`Actions::start_agents`]) or
/// once the Turn has ended (the shell). The call's result, or why nothing was launched, which
/// counts as failed.
fn launch<E: Effects>(
    actions: &mut Actions<E>,
    call: &str,
    description: &str,
    child: Child,
) -> Result<String, String> {
    let session = actions.session.as_ref().map(|(id, _)| id.clone());
    let cwd = actions.cwd();
    let id = &child.turn.id;
    let session = session.as_deref().unwrap_or_default();
    let file = match actions.effects.agent_output(id, &cwd, session) {
        Ok(file) => file,
        // One that its call waits for runs without the file, as within the Turn ([`delegated`]).
        Err(_) if child.awaited.is_some() => actions
            .effects
            .agent_output_path(id, &cwd, session)
            .unwrap_or_default(),
        Err(error) => {
            actions.agents.stats.failed += 1;
            return Err(format!("The sub-agent could not be launched: {error}"));
        }
    };
    let text = launch_text(id, &file, child.continuable);
    // One whose call waits for it counts once it goes on in the background.
    if child.awaited.is_none() {
        actions.agents.stats.launched += 1;
    }
    actions.agents.queued.push_back(Queued {
        description: description.to_owned(),
        call: call.to_owned(),
        child,
        file,
    });
    actions.start_agents();
    Ok(text)
}

#[cfg(test)]
pub(super) fn run<E: Effects>(
    actions: &mut Actions<E>,
    call: &ToolUse,
    grant: Grant,
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    cancel: &Cancel,
    denials: &mut Vec<ToolUse>,
    before: &mut super::BeforeTool<'_>,
) -> Result<(ToolResult, Report), TurnError> {
    run_with_questions(
        actions,
        call,
        grant,
        send,
        cancel,
        denials,
        before,
        &mut |_, _| Answer::Unanswerable,
        &mut |_, _| {},
        &[],
        "",
    )
}

/// Runs the Agent `call`, allowed under `grant`. With run_in_background false the sub-agent runs
/// within the call, which hands its final message back
/// (fixtures/background/subagent-run-print.json, run-2). Otherwise, with true or without the
/// member, it is launched in the background and the call answers at once (run-1 there;
/// chunk-g998fret.js, `dr`), as every call is while RYUZI_FORK_SUBAGENT is set
/// (subagent-types-print.json, fork-set), and in the shell while it is unset too
/// (agent-shell-offer-120x40.json, foreground-unset and foreground-false-running). With
/// RYUZI_DISABLE_BACKGROUND_TASKS set each runs within its call. `history` is the conversation of
/// the call so far, which a fork carries.
#[allow(clippy::too_many_arguments)]
pub(super) fn run_with_questions<E: Effects>(
    actions: &mut Actions<E>,
    call: &ToolUse,
    grant: Grant,
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    cancel: &Cancel,
    denials: &mut Vec<ToolUse>,
    before: &mut super::BeforeTool<'_>,
    ask: &mut Ask<'_>,
    observe: &mut dyn FnMut(Step<'_>, Meta),
    history: &[Message],
    model: &str,
) -> Result<(ToolResult, Report), TurnError> {
    let refused = |text: String| Ok((ToolResult::not_run(&call.id, text), Report::Refused));
    let ran = Report::Ran {
        grant,
        shell: None,
        change: None,
    };
    // The roster is flat, and a teammate's own sub-agents run within their calls
    // (fixtures/background/team-in-process-120x40.json, t-nested and t-nofork; chunk-g998fret.js,
    // `subagent_nested_teammate` and `subagent_teammate_background_denied`).
    let by_teammate = actions.judged().teammate.is_some();
    let named = call.text("name").filter(|name| !name.is_empty());
    // A teammate launched alone starts none either, in any of its conversations
    // (teammate-alone-print.json, a-spawn).
    if named.is_some() && (by_teammate || actions.agents.alone.is_some()) {
        return refused(team::NESTED.to_owned());
    }
    if by_teammate && (call.input.get("run_in_background")).is_some_and(|value| value == true) {
        return refused(team::BACKGROUND.to_owned());
    }
    // A named call of the main conversation starts a teammate, unless the call itself asks for a
    // checkout or a fork of its own (chunk-g998fret.js, `spawnTeammate`).
    let main = actions.judged().agents == Scope::Main;
    let teammate = named.filter(|_| {
        actions.agents.teaming
            && main
            && !actions.forks(call)
            && call.text("isolation").is_none()
            && call.text("cwd").is_none()
    });
    let mut child = match prepare(actions, call, history, model, teammate.is_some()) {
        Ok(child) => child,
        Err(text) => return refused(text),
    };
    child.turn = child.turn.within(actions.agents.driving.clone());
    if by_teammate && child.background {
        return refused(format!(
            "In-process teammates cannot spawn background agents: agent type '{}' is defined \
             with background: true.",
            child.kind
        ));
    }
    match elsewhere::released(actions, &child, cancel) {
        Ok(()) => {}
        Err(Denial::Refused(text)) => {
            actions.agents.stats.failed += 1;
            return refused(text);
        }
        Err(Denial::Stopped) => return Ok(rejected(&call.id, "")),
    }
    if let Some(name) = teammate {
        // A failed call, which the shell shows under its Agent row (t-tmux, t-iterm2).
        if let Some(text) = team::pane_refusal(actions.agents.mode) {
            return Ok((ToolResult::ran(&call.id, text, Some(true)), ran));
        }
        let text = spawn(actions, call, name, child);
        return Ok((ToolResult::ran(&call.id, text, None), ran));
    }
    // The disable switch (ticket 13) keeps every sub-agent in the foreground, a print mode
    // sub-agent's own launch (ticket 02) included. In coordinator mode every other launch is a
    // background one, whatever the call asks, a worker's own included
    // (fixtures/background/coordinator-print.json, coord-foreground and coord-nested).
    let coordinated = actions.judged().coordinator.is_some();
    let background = !actions.agents.foreground
        && !by_teammate
        && (coordinated
            || nesting::headless(actions, call, &child).unwrap_or_else(|| {
                actions.agents.apart
                    || child.background
                    || !matches!(call.input.get("run_in_background"), Some(value) if value == false)
            }));
    announce(&mut child, !background);
    child.choices.foreground = !background;
    let (id, inbox) = (child.turn.id.clone(), child.inbox.clone());
    // Before it runs, since it may send a message or be sent one at once.
    let known = actions.agents.known.clone();
    let parent = actions.agent_owner.as_ref().map(|own| own.id.clone());
    known.add(Listed::launched(
        call,
        &id,
        &child.kind,
        parent,
        child.started,
        inbox.clone(),
    ));
    if background {
        let description = call.text("description").unwrap_or_default();
        inbox.show();
        return match launch(actions, &call.id, description, child) {
            Ok(text) => Ok((ToolResult::ran(&call.id, text, None), ran)),
            Err(text) => {
                known.remove(&id);
                refused(text)
            }
        };
    }
    // One the main conversation starts in the shell runs on a thread of its own, for the footer
    // lists it while its call waits (agent-switches-120x40.json, disable-agent `running`), and
    // with the automatic switch in print mode too, so that it can go on in the background.
    let moving = actions.agents.moving.clone();
    let beside = moving.is_some() || actions.judged().entrypoint == Entrypoint::Shell;
    if beside && !by_teammate && actions.agent_owner.is_none() && actions.starts_agents() {
        let answered = awaited::run(
            actions,
            call,
            child,
            moving.as_deref(),
            cancel,
            denials,
            observe,
        );
        return match answered {
            Ok(awaited::Answered::Result(result)) => Ok((result, ran)),
            Ok(awaited::Answered::Stopped(left)) => Ok(rejected(&call.id, &left)),
            Err(TurnError::Invalid(text)) => {
                known.remove(&id);
                refused(text)
            }
            Err(interrupted) => Err(interrupted),
        };
    }
    // The conversation that called goes on where it works once the child has ended.
    let outer = actions.agents.worktree_root.clone();
    let Ready { apart, made } = ready(actions, &mut child, cancel);
    let made = match made {
        Ok(made) => made,
        Err(_) if cancel.is_cancelled() => {
            known.remove(&id);
            return Ok(rejected(&call.id, ""));
        }
        Err(reason) => {
            known.remove(&id);
            actions.agents.stats.failed += 1;
            let text = format!("The sub-agent was not started: {reason}");
            return Ok((ToolResult::ran(&call.id, text, Some(true)), ran));
        }
    };
    let delegated = delegated(actions, &child, call);
    if let Some(started) = &delegated {
        observe(Step::Delegated(started), Meta::Ordinary);
    }
    let tap = child.tap.take();
    let file = delegated.as_ref().map(|task| task.task.file.clone());
    let mut run = None;
    let description = call.text("description").unwrap_or_default();
    let task = child.task(&call.id, description, PathBuf::new(), None);
    let mut held = Held::open(actions.agents.keep.as_ref(), &task);
    let unopened = held.unopened.take();
    let mut ended = drive(
        actions,
        &mut child,
        &call.id,
        false,
        &mut recorded(&unopened, send),
        cancel,
        denials,
        before,
        ask,
        &mut |message, detail| held.record(message, detail),
        observe,
        tap,
        &mut run,
    );
    let kept = settle_own(actions, &child, made, &mut ended);
    held.ended(&ended);
    actions.agents.worktree_root = outer;
    let status = match &ended {
        Ok(Ended::Completed(..)) => Status::Completed,
        Ok(Ended::Failed(_) | Ended::Terminated(..)) => Status::Failed,
        Ok(Ended::Stopped) | Err(_) => Status::Killed,
    };
    // One that leaves nothing to go on from.
    if run.is_none() || status == Status::Killed {
        inbox.close();
        inbox.finish(child.run(), status);
    }
    let ended = ended?;
    let end = match &ended {
        Ended::Stopped => None,
        Ended::Completed(text, tokens, calls) => Some(Ok(Final {
            text: text.clone(),
            tokens: *tokens,
            tool_uses: *calls,
            duration_ms: child.started.elapsed().as_millis() as u64,
        })),
        Ended::Failed(reason) | Ended::Terminated(reason, _) => Some(Err(reason.clone())),
    };
    if let Some(Ok(end)) = &end {
        actions.agents.totals = Some(end.totals());
    }
    if let (Some(mut task), Some(end)) = (delegated, end) {
        // The ends taken up while it ran came before its own (sub-agent-senders-print.json,
        // p-sender-fg, taskRecords).
        for ended in std::mem::take(&mut actions.untold) {
            observe(Step::Ended(&ended), Meta::Ordinary);
        }
        if let Some(launched) = &mut task.launched {
            launched.end = Some(end);
        }
        observe(Step::Delegated(&task), Meta::Ordinary);
    }
    let Some(result) = answer(&call.id, &child, &ended, kept.as_ref()) else {
        return Ok(rejected(&call.id, &worktree_lines(kept.as_ref())));
    };
    // Kept for a message to resume it, hidden from the listings until then
    // (agent-resume-print.json, p-fg).
    if let Some(run) = run {
        let left = resume::Left {
            ran: run,
            interrupted: false,
            foreground: true,
            file,
            worktree: kept,
        };
        let number = child.run();
        resume::keep(child, left, apart);
        inbox.finish(number, status);
    }
    Ok((result, ran))
}

/// The result of the Agent call `call` whose sub-agent was stopped, with the lines `left` that name
/// the worktree it left ([`worktree_lines`]).
fn rejected(call: &str, left: &str) -> (ToolResult, Report) {
    let text = format!("{}{left}", super::REJECTED);
    (ToolResult::not_run(call, text), Report::Rejected)
}

/// What answers the Agent call `call` that waited for `child`, which `ended` and left the
/// worktree `kept`: nothing when it was stopped. One that did not complete left its work there
/// too (ADR 0096).
fn answer(
    call: &str,
    child: &Child,
    ended: &Ended,
    kept: Option<&(PathBuf, String)>,
) -> Option<ToolResult> {
    let left = worktree_lines(kept);
    let (text, error) = match ended {
        Ended::Stopped => return None,
        Ended::Completed(text, tokens, calls) => {
            (hand_back(text, child, *tokens, *calls, kept), None)
        }
        Ended::Failed(reason) => (
            format!("The sub-agent ended without a final message: {reason}{left}"),
            Some(true),
        ),
        Ended::Terminated(reason, advice) => (format!("{reason}{advice}{left}"), Some(true)),
    };
    Some(ToolResult::ran(call, text, error))
}

/// Under print mode's entrypoint, the sub-agent `child` that the foreground Agent `call` starts,
/// as the task its records tell, with an output file among the Session's background output
/// (fixtures/background/task-records-print.json, fg-read: task_started, task_updated and
/// task_notification, with no list of background tasks). Without a temporary directory its
/// output file is named by an empty path.
fn delegated<E: Effects>(
    actions: &mut Actions<E>,
    child: &Child,
    call: &ToolUse,
) -> Option<Background> {
    if actions.judged().entrypoint != Entrypoint::Print {
        return None;
    }
    let session = actions.session.as_ref().map(|(id, _)| id.clone());
    let cwd = actions.cwd();
    let session = session.as_deref().unwrap_or_default();
    let id = &child.turn.id;
    // The foreground call can finish without the empty file. Its notification still names
    // the path (chunk-aqsawjv1.js, Sk, and chunk-7667f2b3.js, Ay and P4a).
    let file = match actions.effects.agent_output(id, &cwd, session) {
        Ok(file) => file,
        Err(_) => actions
            .effects
            .agent_output_path(id, &cwd, session)
            .unwrap_or_default(),
    };
    let description = call.text("description").unwrap_or_default();
    Some(child.task(&call.id, description, file, None))
}

/// Runs the background sub-agent handed to a worker, leaving its notification
/// in the worker's Actions unless the sub-agent was stopped.
#[allow(clippy::too_many_arguments)]
fn run_launched<E: Effects>(
    actions: &mut Actions<E>,
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    cancel: &Cancel,
    denials: &mut Vec<ToolUse>,
    before: &mut super::BeforeTool<'_>,
    observe: &mut dyn FnMut(Step<'_>, Meta),
    ask: &mut Ask<'_>,
    record: &mut super::RecordMessage<'_>,
) {
    while let Some(mut queued) = actions.agents.queued.pop_front() {
        let isolated = actions.agents.ready.take();
        let Ready { apart, made } =
            isolated.unwrap_or_else(|| ready(actions, &mut queued.child, cancel));
        // A resumed sub-agent whose worktree was kept goes on in it.
        let resumed = queued.child.resumed.as_ref();
        let worktree = resumed.and_then(|resumed| resumed.worktree.clone());
        if let (Some((path, _)), true) = (&worktree, actions.agents.live.is_some()) {
            actions.agents.worktree_root = Some(Arc::new(path.clone()));
        }
        let continued = resumed.is_some_and(|resumed| resumed.continued);
        let mut run = None;
        let (ended, kept) = match made {
            Ok(made) => {
                let tap = queued.child.tap.take();
                let mut ended = drive(
                    actions,
                    &mut queued.child,
                    &queued.call,
                    true,
                    send,
                    cancel,
                    denials,
                    before,
                    ask,
                    record,
                    observe,
                    tap,
                    &mut run,
                );
                let kept = settle_own(actions, &queued.child, made, &mut ended);
                (ended, kept.or(worktree))
            }
            Err(_) if cancel.is_cancelled() => (Ok(Ended::Stopped), None),
            Err(reason) => {
                actions.agents.stats.failed += 1;
                let reason = format!("The sub-agent was not started: {reason}");
                (Ok(Ended::Terminated(reason, "")), None)
            }
        };
        let child = &queued.child;
        // Whether its call waited for it to its end, which that call then tells.
        let within = child.awaited.as_ref().is_some_and(|awaited| {
            let ended = ended.as_ref().ok();
            awaited.end(ended.and_then(|ended| answer(&queued.call, child, ended, kept.as_ref())))
        });
        let advice = match &ended {
            Ok(Ended::Terminated(_, advice)) => *advice,
            _ => "",
        };
        let end = match ended {
            Ok(Ended::Completed(text, tokens, calls)) => Ok(Final {
                text,
                tokens,
                tool_uses: calls,
                duration_ms: child.started.elapsed().as_millis() as u64,
            }),
            Ok(Ended::Failed(reason) | Ended::Terminated(reason, _)) => Err(reason),
            Ok(Ended::Stopped) | Err(_) => {
                // Stopped, it is kept too (agent-resume-print.json, p-stopped), unless it was
                // stopped within its call.
                retain(queued, run.filter(|_| !within), (true, false), kept, apart);
                actions.agents.queued.clear();
                return;
            }
        };
        // One that waited for its own sub-agents is told as the comparator tells a sub-agent
        // that resumed: by no call (nested-agents-120x40.json, expected.notice). So is a run
        // that went on by itself with a waiting message (agent-resume-print.json, p-race).
        let call = match std::mem::take(&mut actions.agents.parked) || continued {
            true => "",
            false => queued.call.as_str(),
        };
        let (notice, summary) = notice(
            &child.turn.id,
            call,
            &queued.file,
            &queued.description,
            (&end, advice),
            kept.as_ref(),
            child.continuable,
        );
        let notification = Notification {
            told: Told::Ended,
            prompt: bash::notification(&notice),
            notice,
            summary,
            code: i32::from(end.is_err()),
            ended: queued.task(Some(end), actions.running_tasks()),
            agent: false,
            workflow: false,
            event: None,
        };
        observe(Step::Ended(&notification), Meta::Ordinary);
        actions.taken.push_back(notification);
        retain(queued, run, (false, within), kept, apart);
    }
}

/// Keeps the background sub-agent of `queued` for a message to resume it, as its `run` left it,
/// unless it is one no message resumes, which leaves no run. It says whether that run was
/// interrupted, and whether it ended within its call.
fn retain(
    queued: Queued,
    run: Option<resume::Ran>,
    (interrupted, foreground): (bool, bool),
    worktree: Option<(PathBuf, String)>,
    apart: resume::Apart,
) {
    let Some(ran) = run else {
        return;
    };
    let left = resume::Left {
        ran,
        interrupted,
        foreground,
        file: Some(queued.file),
        worktree,
    };
    resume::keep(queued.child, left, apart);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::agent::{agent, merged};

    /// The fork /subtask sends off is named after its task's first three words
    /// (subtask-command-120x40.json: say-subtaskresult, say-firstresult; chunk-axrrp8bz.js, `ne`).
    #[test]
    fn a_subtask_is_named_after_its_first_three_words() {
        assert_eq!(subtask_name("Say SUBTASK_RESULT."), "say-subtaskresult");
        assert_eq!(
            subtask_name("  Say  FIRST_RESULT. now please "),
            "say-firstresult-now"
        );
        assert_eq!(subtask_name("-- ?? !!"), "fork");
        assert_eq!(
            subtask_name("Abcdefghijklmnop qrstuvwxyz0123"),
            "abcdefghijklmnop-qrstuvw"
        );
        assert_eq!(subtask_description("Say\n  it."), "Say it.");
        let long = "x".repeat(51);
        assert_eq!(subtask_description(&long), format!("{}…", "x".repeat(49)));
        assert_eq!(subtask_description(&long[1..]), "x".repeat(50));
    }

    /// A Session's journal keeps of a sub-agent's end only the text the Model read.
    #[test]
    fn a_final_message_comes_back_out_of_its_frame() {
        for text in ["Done.", "One\n\n  two\n three", ""] {
            let framed = handed_back(text);
            assert_eq!(final_message(&framed).as_deref(), Some(text));
            let whole = format!("{framed}\nagentId: a0123456789abcdef");
            assert_eq!(final_message(&whole).as_deref(), Some(text));
        }
        assert_eq!(final_message("Async agent launched.\n  Later."), None);
        assert_eq!(final_message(HANDED_BACK), None);
    }

    /// What a sub-agent came to is read from the journal's object, and without one from the end
    /// of the text the Model read, never from the report in it.
    #[test]
    fn the_totals_come_from_the_journal_or_the_end_of_a_hand_back() {
        let usage = "<usage>subagent_tokens: 17\ntool_uses: 2\nduration_ms: 345</usage>";
        let report = handed_back(usage);
        assert_eq!(totals(None, &report), None);
        let whole = format!("{report}\nagentId: a0123456789abcdef\n{usage}");
        assert_eq!(totals(None, &whole), Some((17, 2, 345)));
        let end = Final {
            text: "Done.".into(),
            tokens: 13,
            tool_uses: 1,
            duration_ms: 1_000,
        };
        assert_eq!(totals(Some(&end.totals()), &whole), Some((13, 1, 1_000)));
    }

    #[test]
    fn agent_validation_accepts_the_offered_enums() {
        let mut call = ToolUse {
            id: "call".into(),
            name: "Agent".into(),
            input: serde_json::from_str(r#"{"description":"Check","prompt":"Check it"}"#).unwrap(),
        };
        let schema: Value = serde_json::from_str(SPEC.schema).unwrap();
        for key in ["model", "effort", "isolation"] {
            for value in schema["properties"][key]["enum"].as_array().unwrap() {
                call.input.insert(key.into(), value.clone());
                assert!(valid(&call), "{key} = {value}");
            }
            for invalid in [Value::from("unknown"), Value::Bool(true)] {
                call.input.insert(key.into(), invalid);
                assert!(!valid(&call), "{key}");
            }
            call.input.remove(key);
        }
    }

    fn declaring(name: &str, tools: &[&str]) -> Agent {
        let mut agent = agent(name, "Described");
        agent.tools = Tools::Only(tools.iter().map(|tool| tool.to_string()).collect());
        agent
    }

    const ALL: &[BuiltIn] = &BuiltIn::ALL;

    /// The file agent a test defines, as the type found for it.
    fn file(kind: Result<Kind<'_>, String>) -> &Agent {
        match kind {
            Ok(Kind::File(agent)) => agent,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_list_names_each_type_in_the_order_of_the_names() {
        let built_in = [HEADING, EXPLORE_LINE, GENERAL_LINE, PLAN_LINE, STATUS_LINE];
        assert_eq!(list(&[], ALL, &Policy::default()), built_in.join("\n"));
        let agents = merged(
            vec![agent("Zeta", "Last"), agent("alpha", "First")],
            vec![declaring("probe-agent", &["Read", "Bogus", "Bash(git *)"])],
        );
        let expected = [
            HEADING,
            "- alpha: First (Tools: All tools)",
            EXPLORE_LINE,
            GENERAL_LINE,
            PLAN_LINE,
            "- probe-agent: Described (Tools: Read, Bogus, Bash(git *))",
            STATUS_LINE,
            "- Zeta: Last (Tools: All tools)",
        ];
        assert_eq!(list(&agents, ALL, &Policy::default()), expected.join("\n"));
        assert_eq!(list(&[], &[], &Policy::default()), "");
    }

    #[test]
    fn a_file_agent_named_like_a_built_in_type_replaces_it() {
        let agents = [declaring(GENERAL, &["Read"])];
        let expected = [
            HEADING,
            EXPLORE_LINE,
            "- general-purpose: Described (Tools: Read)",
            PLAN_LINE,
            STATUS_LINE,
        ];
        assert_eq!(list(&agents, ALL, &Policy::default()), expected.join("\n"));
        assert_eq!(find(&agents, ALL, GENERAL), Ok(Kind::File(&agents[0])));
        assert_eq!(find(&[], ALL, GENERAL), Ok(Kind::BuiltIn(BuiltIn::General)));
        let agents = [declaring("Explore", &["Read"])];
        assert!(list(&agents, ALL, &Policy::default())
            .contains("\n- Explore: Described (Tools: Read)\n"));
        assert_eq!(find(&agents, ALL, "Explore"), Ok(Kind::File(&agents[0])));
        assert_eq!(
            find(&[], ALL, "explore"),
            Ok(Kind::BuiltIn(BuiltIn::Explore))
        );
    }

    #[test]
    fn a_type_is_found_by_its_exact_name_before_its_normalized_name() {
        let agents = merged(
            vec![
                agent("probe-agent", "Dashed"),
                agent("probe_agent", "Lined"),
            ],
            vec![agent("Helper", "Helps")],
        );
        assert_eq!(file(find(&agents, ALL, "probe_agent")).description, "Lined");
        assert_eq!(file(find(&agents, ALL, "HELPER")).description, "Helps");
        assert_eq!(
            find(&agents, ALL, "General Purpose"),
            Ok(Kind::BuiltIn(BuiltIn::General))
        );
        assert_eq!(
            find(&agents, ALL, "ProbeAgent").unwrap_err(),
            "Agent type 'ProbeAgent' is ambiguous \u{2014} matches probe-agent, probe_agent. \
             Use the exact name: probe-agent or probe_agent"
        );
        for given in ["nope", "", "--"] {
            assert_eq!(
                find(&agents, ALL, given).unwrap_err(),
                format!(
                    "Agent type '{given}' not found. Available agents: Explore, general-purpose, \
                     Helper, Plan, probe-agent, probe_agent, statusline-setup"
                )
            );
        }
        assert_eq!(
            find(&[], &[], GENERAL).unwrap_err(),
            "Agent type 'general-purpose' not found. Available agents: none"
        );
    }

    #[test]
    fn restrict_keeps_parent_limits() {
        let mut child = super::super::Judgement::default();
        child.places.add("workspace".into());
        child.agent_exclusions.push("Bash");
        child.agent_tools = Some(vec!["Read", "Grep", "Bash"]);
        let mut file = declaring("helper", &["Read", "Grep", "Bash", "Write"]);
        file.disallowed_tools.push("Grep".into());
        restrict(&mut child, &file, true).unwrap();
        assert!(child.agent_exclusions.contains(&"Bash"));
        assert!(child.agent_exclusions.contains(&"Grep"));
        assert_eq!(child.agent_tools.unwrap(), ["Read"]);
    }

    #[test]
    fn a_launch_names_the_sub_agent_and_its_output_file() {
        let file = Path::new(r"D:\t\a1.output");
        // Delivery can happen on a later request of this same Turn (in-turn-tool).
        let launch = launch_text("a1", file, true);
        let specs = [
            SPEC,
            WITHOUT_FORK,
            APART,
            REQUIRED[0],
            REQUIRED[1],
            REQUIRED[2],
        ];
        for spec in specs {
            assert!(
                !spec.description.contains("after your turn"),
                "{}",
                spec.description
            );
            assert!(spec.description.contains("notification"));
        }
        assert!(!launch.contains("after this turn"));
        assert!(launch.starts_with("Async agent launched successfully.\nagentId: a1\n"));
        assert!(launch.contains("\noutput_file: D:\\t\\a1.output\n"));
        assert!(launch.contains("notification") && launch.contains("Go on"));
        let task = Task {
            id: "a1".to_owned(),
            file: file.to_owned(),
        };
        assert_eq!(
            launch_record(&task, "Say it", "model-1", "Say <it>.", true).to_string(),
            r#"{"isAsync":true,"status":"async_launched","agentId":"a1","description":"Say it","resolvedModel":"model-1","prompt":"Say <it>.","outputFile":"D:\\t\\a1.output","canReadOutputFile":true,"canContinueAgent":true}"#
        );
    }

    #[test]
    fn a_notice_tells_a_completed_sub_agent_with_its_result_and_usage() {
        let file = Path::new(r"D:\t\a1.output");
        let report = |text: &str| {
            Ok(Final {
                text: text.to_owned(),
                tokens: 17,
                tool_uses: 2,
                duration_ms: 345,
            })
        };
        let (told, summary) = notice(
            "a1",
            "toolu_1",
            file,
            "Say \"it\" & go",
            (&report("1 < 2\nend"), ""),
            None,
            true,
        );
        assert_eq!(summary, "Agent \"Say \"it\" & go\" finished");
        assert_eq!(
            told,
            format!(
                "{NOTICE}\n\n<task-notification>\n<task-id>a1</task-id>\n<tool-use-id>toolu_1\
                 </tool-use-id>\n<output-file>D:\\t\\a1.output</output-file>\n<status>completed\
                 </status>\n<summary>{}</summary>\n<note>{NOTE}</note>\n<result>{}</result>\n\
                 <usage><subagent_tokens>17</subagent_tokens><tool_uses>2</tool_uses>\
                 <duration_ms>345</duration_ms></usage>\n</task-notification>",
                monitor::escape(&summary),
                monitor::escape("1 < 2\nend")
            )
        );
        assert_ne!(monitor::escape("1 < 2"), "1 < 2");
        assert_eq!(
            bash::summary_of(&bash::notification(&told)),
            Some(monitor::escape(&summary).as_str())
        );
        let (told, _) = notice(
            "a1",
            "toolu_1",
            file,
            "Say it",
            (&report(""), ""),
            None,
            true,
        );
        assert!(!told.contains("<result>"), "{told}");
        assert!(
            told.contains("</note>\n<usage><subagent_tokens>17"),
            "{told}"
        );
        // A worktree kept for the sub-agent follows its usage
        // (fixtures/background/subagent-worktree-print.json, bg-write).
        let kept = (
            PathBuf::from(r"D:\w\.ryuzi\worktrees\agent-a1"),
            "worktree-agent-a1".to_owned(),
        );
        let (told, _) = notice(
            "a1",
            "toolu_1",
            file,
            "Say it",
            (&report(""), ""),
            Some(&kept),
            true,
        );
        assert!(
            told.ends_with(
                "</duration_ms></usage>\n<worktree><worktreePath>D:\\w\\.ryuzi\\worktrees\\\
                 agent-a1</worktreePath><worktreeBranch>worktree-agent-a1</worktreeBranch>\
                 </worktree>\n</task-notification>"
            ),
            "{told}"
        );
    }

    #[test]
    fn a_notice_tells_a_failed_sub_agent_with_its_reason_alone() {
        let file = Path::new(r"D:\t\a1.output");
        let end = Err("Error: Reached max turns (2)".to_owned());
        let (told, summary) = notice("a1", "toolu_1", file, "Say it", (&end, ""), None, true);
        assert_eq!(
            summary,
            "Agent \"Say it\" failed: Error: Reached max turns (2)"
        );
        assert_eq!(
            told,
            format!(
                "{NOTICE}\n\n<task-notification>\n<task-id>a1</task-id>\n<tool-use-id>toolu_1\
                 </tool-use-id>\n<output-file>D:\\t\\a1.output</output-file>\n<status>failed\
                 </status>\n<summary>{summary}</summary>\n<note>{NOTE}</note>\n\
                 </task-notification>"
            )
        );
    }

    /// The work a failed sub-agent left is found by its notification, last as in a completed one's.
    #[test]
    fn a_notice_names_the_worktree_kept_for_a_failed_sub_agent() {
        let end = Err("Error: Reached max turns (2)".to_owned());
        let kept = (
            PathBuf::from(r"D:\w\.ryuzi\worktrees\agent-a1"),
            "worktree-agent-a1".to_owned(),
        );
        let file = Path::new(r"D:\t\a1.output");
        let end = (&end, " Try again.");
        let (told, _) = notice("a1", "toolu_1", file, "Say it", end, Some(&kept), true);
        assert!(
            told.ends_with(
                "<note>Try again.</note>\n<worktree><worktreePath>D:\\w\\.ryuzi\\worktrees\\\
                 agent-a1</worktreePath><worktreeBranch>worktree-agent-a1</worktreeBranch>\
                 </worktree>\n</task-notification>"
            ),
            "{told}"
        );
    }

    #[test]
    fn a_declared_list_gives_its_known_tools_once_in_declared_order() {
        let tools = |tools: &[&str]| -> Result<_, String> {
            let agent = declaring("picky", tools);
            let mut child = super::super::Judgement::default();
            child.places.add("workspace".into());
            restrict(&mut child, &agent, true)?;
            Ok(child.agent_tools.unwrap())
        };
        assert_eq!(
            tools(&[
                "Grep",
                "Read",
                "Bogus",
                "NotebookEdit",
                "Bash(git *)",
                "Read"
            ])
            .unwrap(),
            ["Grep", "Read", "NotebookEdit", "Bash"]
        );
        assert_eq!(tools(&[]).unwrap(), [""; 0]);
        assert_eq!(tools(&["Agent", "Read"]).unwrap(), ["Read"]);
        let refusal = |reasons: &str| {
            format!(
                "Agent 'picky' would be spawned with zero tools \u{2014} refusing. Its tools \
                 list resolved to nothing: {reasons}. Fix the agent's tools frontmatter or pass \
                 a different subagent_type."
            )
        };
        assert_eq!(
            tools(&["Bogus", "Nope(x)"]).unwrap_err(),
            refusal("unrecognized [Bogus, Nope(x)]")
        );
        assert_eq!(
            tools(&["Agent", "mcp__peer__tool", "Agent(x)"]).unwrap_err(),
            refusal("unrecognized [mcp__peer__tool]; not available to subagents [Agent, Agent(x)]")
        );
        assert_eq!(
            tools(&["Agent"]).unwrap_err(),
            refusal("not available to subagents [Agent]")
        );
    }

    /// A worktree port whose answers each test sets: what git says the worktree holds, whether
    /// the removal's own checks pass, and what was asked of it.
    #[derive(Default)]
    struct Worktrees {
        changes: Option<worktree::Changes>,
        removable: bool,
        removed: bool,
        unlocked: bool,
        repository: bool,
    }

    impl Effects for &mut Worktrees {
        fn has_shell(&self) -> bool {
            false
        }
        fn bash(
            &mut self,
            _: &super::super::ShellCommand<'_>,
            _: &Cancel,
        ) -> Result<super::super::ShellRun, String> {
            Err("no shell".into())
        }
        fn read(&mut self, _: &Path) -> std::io::Result<Vec<u8>> {
            Err(std::io::ErrorKind::NotFound.into())
        }
        fn open_read(&mut self, _: &Path) -> std::io::Result<(u64, Box<dyn std::io::Read>)> {
            Err(std::io::ErrorKind::NotFound.into())
        }
        fn write(&mut self, _: &Path, _: &[u8]) -> std::io::Result<()> {
            Ok(())
        }
        fn exists(&self, path: &Path) -> bool {
            // The agent's worktree folder is there until a removal succeeds.
            (self.repository && path.ends_with(".git")) || path == made().path
        }
        fn is_dir(&self, _: &Path) -> bool {
            false
        }
        fn resolved(&self, path: &Path) -> Option<PathBuf> {
            Some(path.to_owned())
        }
        fn find_files(
            &mut self,
            _: &super::super::search::FileQuery,
        ) -> Result<super::super::search::SearchResult<super::super::search::Found>, String>
        {
            Err("none".into())
        }
        fn search(
            &mut self,
            _: &super::super::search::LineQuery,
        ) -> Result<super::super::search::SearchResult<super::super::search::FileHits>, String>
        {
            Err("none".into())
        }
        fn worktree_changes(&self, _: &Path, base: &str) -> Option<worktree::Changes> {
            assert_eq!(base, "base");
            self.changes
        }
        fn remove_worktree(
            &mut self,
            session: &worktree::Session,
            discard: bool,
        ) -> Result<(), worktree::RemovalError> {
            assert!(!discard, "an agent's worktree is never removed by force");
            assert_eq!(
                session.lock.as_deref(),
                Some("ryuzi agent agent-a1 (pid 7)")
            );
            self.removed = true;
            match self.removable {
                true => Ok(()),
                false => Err(worktree::RemovalError::Worktree("not the owner".into())),
            }
        }
        fn unlock_worktree(&mut self, _: &worktree::Session) -> Result<(), String> {
            self.unlocked = true;
            Ok(())
        }
    }

    /// The worktree made for sub-agent `a1`, as [`isolate`] keeps it.
    fn made() -> worktree::Session {
        worktree::Made {
            path: PathBuf::from(r"D:\p\ws\.ryuzi\worktrees\agent-a1"),
            branch: "worktree-agent-a1".into(),
            repository: PathBuf::from(r"D:\p\ws"),
            base: "base".into(),
            lock: worktree::agent_lock_reason("agent-a1", 7),
        }
        .entered(PathBuf::from(r"D:\p\ws"))
    }

    /// What [`settle`] does with the worktree of a sub-agent that ended, when the port answers as
    /// `port` says: whether it was kept, and what was asked of the port.
    fn settled(mut port: Worktrees) -> (Option<(PathBuf, String)>, Worktrees) {
        let kept = {
            let places = super::super::tests::places();
            let mut actions = Actions::new(Default::default(), places, &mut port);
            let checkout = Checkout {
                session: made(),
                verify: Box::new(|_| true),
            };
            settle(&mut actions, "a1", Some(checkout), &mut Ok(Ended::Stopped))
        };
        (kept, port)
    }

    /// Until the run of a stopped sub-agent has ended, its worktree is told of as one that stays only
    /// if it holds changes. One that went with the run is not told of.
    #[test]
    fn a_worktree_whose_run_goes_on_is_told_of_as_one_that_may_go() {
        let own = OwnWorktree::default();
        own.held().place = Some((r"D:\w\a1".into(), "worktree-a1".into()));
        let told = |own: &OwnWorktree| {
            let left = own.left(Duration::ZERO)?;
            Some([left.lines(), left.element()])
        };
        let elements = "<worktreePath>D:\\w\\a1</worktreePath>\
                        <worktreeBranch>worktree-a1</worktreeBranch></worktree>";
        assert_eq!(
            told(&own).unwrap(),
            [
                "\nworktreePath: D:\\w\\a1 (kept only if it holds changes)\n\
                 worktreeBranch: worktree-a1"
                    .to_owned(),
                format!("<worktree>Kept only if it holds changes: {elements}")
            ]
        );
        own.held().settled = true;
        assert_eq!(
            told(&own).unwrap(),
            [
                "\nworktreePath: D:\\w\\a1\nworktreeBranch: worktree-a1".to_owned(),
                format!("<worktree>{elements}")
            ]
        );
        own.held().place = None;
        assert_eq!(told(&own), None);
    }

    /// A worktree whose state git could not tell is never removed: it stays, unlocked, with its
    /// branch, and the result names it.
    #[test]
    fn an_agent_worktree_of_unknown_state_stays() {
        let (kept, port) = settled(Worktrees::default());
        let want = (made().path, "worktree-agent-a1".to_owned());
        assert_eq!(kept, Some(want));
        assert!(!port.removed);
        assert!(port.unlocked);
    }

    /// An uncommitted file or a commit since the starting commit keeps the worktree.
    #[test]
    fn an_agent_worktree_with_work_stays() {
        let file = worktree::Changes {
            files: 1,
            commits: 0,
        };
        let commit = worktree::Changes {
            files: 0,
            commits: 1,
        };
        for changes in [file, commit] {
            let (kept, port) = settled(Worktrees {
                changes: Some(changes),
                removable: true,
                ..Worktrees::default()
            });
            assert!(kept.is_some(), "{changes:?}");
            assert!(!port.removed, "{changes:?}");
            assert!(port.unlocked);
        }
    }

    /// A clean worktree whose removal finds the registration, the folder, the lock or the branch
    /// not as made (another owner's lock, say) stays as it is, and the result names it.
    #[test]
    fn an_agent_worktree_another_owner_holds_stays() {
        let (kept, port) = settled(Worktrees {
            changes: Some(worktree::Changes::default()),
            ..Worktrees::default()
        });
        assert!(kept.is_some());
        assert!(port.removed, "the removal's own checks were asked");
        assert!(port.unlocked);
    }

    /// A clean worktree the removal finds as made is removed, and the result names none.
    #[test]
    fn an_unchanged_agent_worktree_is_removed() {
        let (kept, port) = settled(Worktrees {
            changes: Some(worktree::Changes::default()),
            removable: true,
            ..Worktrees::default()
        });
        assert_eq!(kept, None);
        assert!(port.removed);
        assert!(!port.unlocked);
    }

    /// In a git repository both Clients isolate both kinds, and print mode refuses them for a
    /// fork. Outside one, remote runs here and worktree is refused.
    #[test]
    fn isolation_follows_the_repository_and_the_client() {
        let cases = [
            (true, Entrypoint::Print, false, "worktree", Ok(true)),
            (true, Entrypoint::Print, false, "remote", Ok(true)),
            (true, Entrypoint::Print, true, "worktree", Err(())),
            (true, Entrypoint::Shell, false, "worktree", Ok(true)),
            (true, Entrypoint::Shell, false, "remote", Ok(true)),
            (true, Entrypoint::Shell, true, "worktree", Ok(true)),
            (false, Entrypoint::Shell, true, "worktree", Err(())),
            (false, Entrypoint::Shell, false, "worktree", Err(())),
            (false, Entrypoint::Shell, false, "remote", Ok(false)),
            (false, Entrypoint::Print, false, "worktree", Err(())),
            (false, Entrypoint::Print, false, "remote", Ok(false)),
        ];
        for (repository, entrypoint, forked, kind, want) in cases {
            let mut port = Worktrees {
                repository,
                ..Worktrees::default()
            };
            let places = super::super::tests::places();
            let actions = Actions::new(Default::default(), places, &mut port);
            actions.judged().entrypoint = entrypoint;
            let got = isolation(&actions, Some(kind), forked).map_err(|_| ());
            assert_eq!(got, want, "{repository} {entrypoint:?} {forked} {kind}");
        }
    }

    fn agent_call(input: &str) -> ToolUse {
        ToolUse {
            id: "call".into(),
            name: "Agent".into(),
            input: serde_json::from_str(input).unwrap(),
        }
    }

    /// The order of subagent-model-print.json: the call, else the type, else the variable;
    /// `inherit` is the Turn's Model; with FORCE only the variable.
    #[test]
    fn a_sub_agent_chooses_its_model_and_effort_in_the_recorded_order() {
        let call = agent_call(r#"{"model":"sonnet","effort":"high"}"#);
        let bare = agent_call("{}");
        let defined = Definition {
            model: Some("haiku".into()),
            effort: Some("low".into()),
            ..Definition::default()
        };
        let inherit = Definition {
            model: Some("inherit".into()),
            ..Definition::default()
        };
        let variable = Defaults {
            model: Some("claude-probe-env-04".into()),
            force: false,
            effort: Some("xhigh".into()),
            workflow: None,
        };
        let forced = Defaults {
            force: true,
            ..variable.clone()
        };
        let none = Defaults::default();
        let pick = |call: &ToolUse, defined: Option<&Definition>, defaults: &Defaults| {
            let (model, effort) = chosen(call, defined, defaults, false);
            (model.unwrap_or_default(), effort.unwrap_or_default())
        };
        let both = |model: &str, effort: &str| (model.to_owned(), effort.to_owned());
        assert_eq!(
            pick(&call, Some(&defined), &variable),
            both("sonnet", "high")
        );
        assert_eq!(pick(&bare, Some(&defined), &variable), both("haiku", "low"));
        assert_eq!(
            pick(&bare, None, &variable),
            both("claude-probe-env-04", "xhigh")
        );
        assert_eq!(pick(&bare, Some(&inherit), &variable), both("", "xhigh"));
        assert_eq!(pick(&bare, None, &none), both("", ""));
        assert_eq!(
            pick(&call, Some(&defined), &forced),
            both("claude-probe-env-04", "high")
        );
        let forced_alone = Defaults {
            force: true,
            ..Defaults::default()
        };
        assert_eq!(pick(&call, Some(&defined), &forced_alone).0, "");
        let inherited = Defaults {
            model: Some("inherit".into()),
            ..forced
        };
        assert_eq!(pick(&call, None, &inherited).0, "");
    }

    #[test]
    fn the_variables_are_read_under_ryuzi_names() {
        let defaults = Defaults::from_env(|name| match name {
            "RYUZI_SUBAGENT_MODEL" => Some(" haiku ".into()),
            "RYUZI_SUBAGENT_MODEL_FORCE" => Some("1".into()),
            "RYUZI_SUBAGENT_EFFORT" => Some("".into()),
            _ => None,
        });
        assert_eq!(
            defaults,
            Defaults {
                model: Some("haiku".into()),
                force: true,
                effort: None,
                workflow: None,
            }
        );
    }

    /// The shell's Agent tool offers the members print mode's does but run_in_background, says
    /// of none that it does not work, and loses the model member with FORCE.
    #[test]
    fn the_shell_offers_print_modes_members() {
        let members = |spec: &ToolSpec| -> Vec<String> {
            let schema: Value = serde_json::from_str(spec.schema).unwrap();
            let members = schema["properties"].as_object().unwrap();
            members.keys().cloned().collect()
        };
        let mut print = members(&SPEC);
        print.retain(|member| member != "run_in_background");
        let offered = |judgement: &super::super::Judgement| -> ToolSpec {
            let tools = judgement.offered(false);
            *tools.iter().find(|tool| tool.name == "Agent").unwrap()
        };
        let mut port = Worktrees::default();
        let places = super::super::tests::places();
        let mut actions = Actions::new(Default::default(), places, &mut port);
        actions.judged().entrypoint = Entrypoint::Shell;
        actions.enable_agents(&Context::default(), Vec::new(), None);
        assert_eq!(members(&offered(&actions.judged())), print);
        let description = offered(&actions.judged()).description;
        assert!(!description.contains("unsupported"));
        actions.set_subagent_defaults(Defaults {
            force: true,
            ..Defaults::default()
        });
        print.retain(|member| member != "model");
        assert_eq!(members(&offered(&actions.judged())), print);
    }

    /// The agent files read again are listed at once and started by the next call, and a call of
    /// a type whose file is gone is refused with the types there are now.
    #[test]
    fn refreshed_agent_files_are_listed_and_started() {
        let mut port = Worktrees::default();
        let places = super::super::tests::places();
        let mut actions = Actions::new(Default::default(), places, &mut port);
        let old = vec![agent("old", "Described"), agent("same", "Described")];
        actions.enable_agents(&Context::default(), old.clone(), None);
        assert!(!actions.judged().refresh_agents(&old));
        let mut new = agent("new", "Described");
        new.definition.effort = Some("low".into());
        let now = [new, agent("same", "Changed")];
        assert!(actions.judged().refresh_agents(&now));
        let listed = actions.judged().agent_list.clone();
        assert!(listed.contains("\n- new: Described") && listed.contains("\n- same: Changed"));
        assert!(!listed.contains("- old:"), "{listed}");
        let mut start = |kind: &str| {
            let input =
                format!(r#"{{"description":"Try","prompt":"Try it","subagent_type":"{kind}"}}"#);
            prepare(&mut actions, &agent_call(&input), &[], "m", false)
        };
        let Ok(started) = start("new") else {
            panic!("the new type did not start");
        };
        assert!(started.choices.any);
        let Err(gone) = start("old") else {
            panic!("a type without a file started");
        };
        assert!(gone.starts_with("Agent type 'old' not found."), "{gone}");
        assert!(gone.contains("new, Plan, same"), "{gone}");
    }

    /// A fork in a worktree of its own was not launched with the defaults (ADR 0096), as any other
    /// agent whose call names an isolation.
    #[test]
    fn an_isolation_is_a_choice_for_a_fork_too() {
        let mut port = Worktrees {
            repository: true,
            ..Worktrees::default()
        };
        let places = super::super::tests::places();
        let mut actions = Actions::new(Default::default(), places, &mut port);
        actions.judged().entrypoint = Entrypoint::Shell;
        actions.enable_agents(&Context::default(), Vec::new(), None);
        for kind in ["fork", GENERAL] {
            for (isolation, chosen) in [("", false), (r#","isolation":"worktree""#, true)] {
                let input = format!(
                    r#"{{"description":"Try","prompt":"Try it","subagent_type":"{kind}"{isolation}}}"#
                );
                let Ok(child) = prepare(&mut actions, &agent_call(&input), &[], "m", false) else {
                    panic!("{kind} did not start");
                };
                assert_eq!(child.choices.any, chosen, "{kind}{isolation}");
            }
        }
    }

    /// An agent file of the fork type's name takes its place while it is there, also one that
    /// comes after the launch: the shell's Agent tool describes no fork, and a call starts the
    /// file's agent.
    #[test]
    fn a_file_named_fork_takes_the_fork_types_place_while_it_is_there() {
        let mut port = Worktrees::default();
        let places = super::super::tests::places();
        let mut actions = Actions::new(Default::default(), places, &mut port);
        actions.judged().entrypoint = Entrypoint::Shell;
        actions.enable_agents(&Context::default(), Vec::new(), None);
        let input = r#"{"description":"Try","prompt":"Try it","subagent_type":"fork"}"#;
        let files = [agent("fork", "Described")];
        for (now, forks) in [(&[][..], true), (&files, false), (&[], true)] {
            actions.judged().refresh_agents(now);
            let offered = actions.judged().offered(false);
            let spec = offered.iter().find(|tool| tool.name == "Agent").unwrap();
            assert_eq!(spec.description.contains(fork!()), forks);
            let Ok(child) = prepare(&mut actions, &agent_call(input), &[], "m", false) else {
                panic!("the type did not start");
            };
            assert_eq!(child.fork.is_some(), forks);
        }
    }

    /// FORCE is on for 1, true, yes and on alone, as the reference reads it (source only,
    /// chunk-9684av70.js `U.bool`): any other value leaves the workflow's Model in force.
    #[test]
    fn force_is_on_for_a_true_value_alone() {
        let read = |force: &str| {
            Defaults::from_env(|name| match name {
                "RYUZI_SUBAGENT_MODEL_FORCE" => Some(force.into()),
                "RYUZI_WORKFLOW_SUBAGENT_MODEL" => Some("probe".into()),
                _ => None,
            })
        };
        for on in ["1", "true", "YES", " on "] {
            assert_eq!((read(on).force, read(on).workflow), (true, None), "{on:?}");
        }
        for off in ["", "0", "false", "no", "off", "2"] {
            let defaults = read(off);
            assert!(!defaults.force, "{off:?}");
            assert_eq!(defaults.workflow.as_deref(), Some("probe"), "{off:?}");
        }
    }

    /// With FORCE the Agent tool loses its model member alone (subagent-model-print.json,
    /// f cases, request 1).
    #[test]
    fn force_takes_the_model_member_out_of_each_agent_schema() {
        for spec in [
            SPEC,
            WITHOUT_FORK,
            APART,
            REQUIRED[0],
            REQUIRED[1],
            REQUIRED[2],
        ] {
            assert!(spec.schema.contains(MODEL_MEMBER));
            let mut schema: Value = serde_json::from_str(spec.schema).unwrap();
            schema["properties"]
                .as_object_mut()
                .unwrap()
                .remove("model");
            let made = forced(spec);
            assert_eq!(serde_json::from_str::<Value>(made.schema).unwrap(), schema);
            assert_eq!(forced(spec).schema.as_ptr(), made.schema.as_ptr());
            assert_eq!(made.description, spec.description);
        }
    }
}
