//! A foreground Agent reuses the Turn loop, with its own messages and tool discovery.
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::{
    judged, run_with_hooks, Actions, Answer, Cancel, Effects, Grant, Message, Reply, Report, Step,
    ToolResult, ToolSpec, ToolUse, TurnError, TurnRequest,
};
use crate::application::chat::{AgentTurn, Request};
use crate::domain::agent::{normalized, tool_name, Agent, Tools};
use crate::domain::context::{attribution_reminder, Context};
use crate::domain::turn::Usage;

pub(super) const SPEC: ToolSpec = ToolSpec {
    name: "Agent",
    description: r#"Starts a sub-agent: a separate conversation with the same Model that works on one task with its own tools and gives back one final answer. The sub-agent sees nothing of this conversation, only the prompt you write, so put everything it needs into the prompt: the goal, what you already know or have ruled out, the files or names to start from, and the form of the answer you want back. Use it for work of many steps whose intermediate output you do not need here, such as a search across many files or a question with several places to look. Do the work yourself when it is a few tool calls or when you already know where to look. The agent types that can be started are listed in this conversation, one per line as "- name: description"; give one as subagent_type, or leave it out for general-purpose. The call returns when the sub-agent has finished. Its result holds the sub-agent's final answer, which the user does not see: say what matters from it in your own reply, and check it before you rely on it. The sub-agent's tool calls fall under the same permission rules as yours."#,
    schema: r#"{"type":"object","properties":{"description":{"type":"string","description":"Three to five words that name the task"},"prompt":{"type":"string","description":"The task for the sub-agent, complete in itself"},"subagent_type":{"type":"string","description":"The agent type to start, as listed; general-purpose when left out"},"run_in_background":{"type":"boolean","description":"Leave out or give false: the call waits for the sub-agent's answer. true is not available and is refused"}},"required":["description","prompt"],"additionalProperties":false}"#,
};

const HEADING: &str = "Agent types the Agent tool can start:";
const GENERAL: &str = "general-purpose";
const GENERAL_LINE: &str = "- general-purpose: For a task of many steps that needs searching, reading and running commands: a question to research across the code, something to find, or a self-contained piece of work to carry out.";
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

#[derive(Default, Clone)]
pub struct Stats {
    pub foreground: usize,
    pub unset: usize,
    pub completed: usize,
    pub failed: usize,
    /// The launches of each type, in the order of the types' first launches
    /// (fixtures/background/subagent-custom-print.json, stdoutJson).
    pub by_type: Vec<(String, usize)>,
}

#[derive(Default)]
pub struct Runner {
    context: Context,
    /// The agents of the launch's agent files, in the order of their names.
    file_agents: Vec<Agent>,
    max_turns: Option<usize>,
    pub stats: Stats,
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
        let mut context = context.clone();
        if let Some(main) = context.system.get_mut(2) {
            INSTRUCTIONS.clone_into(&mut main.text);
        }
        {
            let mut judged = self.judged();
            judged.agents = Scope::Main;
            judged.agent_list = list(&agents);
        }
        self.agents = Runner {
            context,
            file_agents: agents,
            max_turns,
            stats: Stats::default(),
        };
    }
}

/// The agent types in list order: each name with its agent file, or none for the built-in
/// general-purpose type, which a file's agent of exactly that name replaces.
fn types(agents: &[Agent]) -> Vec<(&str, Option<&Agent>)> {
    let mut types: Vec<_> = agents
        .iter()
        .map(|agent| (agent.name.as_str(), Some(agent)))
        .collect();
    if agents.iter().all(|agent| agent.name != GENERAL) {
        let at = types.partition_point(|(name, _)| name.to_lowercase().as_str() < GENERAL);
        types.insert(at, (GENERAL, None));
    }
    types
}

/// The list of agent types the environment message carries while the Agent tool is offered: a
/// file's agent with its description and tools in the comparator's form
/// (fixtures/background/subagent-custom-print.json, entry).
fn list(agents: &[Agent]) -> String {
    let lines = types(agents).into_iter().map(|(name, agent)| match agent {
        Some(agent) => {
            let (description, tools) = (&agent.description, agent.tools_text());
            format!("- {name}: {description} (Tools: {tools})")
        }
        None => GENERAL_LINE.to_owned(),
    });
    let lines: Vec<String> = std::iter::once(HEADING.to_owned()).chain(lines).collect();
    lines.join("\n")
}

/// The type `given` names, none for the built-in general-purpose type: the type of exactly that
/// name, or else the one type whose normalized name is that of `given`. Otherwise the refusal:
/// no such type, with the types there are, or several, with their names.
fn find<'a>(agents: &'a [Agent], given: &str) -> Result<Option<&'a Agent>, String> {
    let types = types(agents);
    if let Some((_, agent)) = types.iter().find(|(name, _)| *name == given) {
        return Ok(*agent);
    }
    let names = |types: Vec<(&str, Option<&Agent>)>| -> Vec<String> {
        types.iter().map(|(name, _)| (*name).to_owned()).collect()
    };
    let wanted = normalized(given);
    let matches: Vec<_> = types
        .iter()
        .copied()
        .filter(|(name, _)| !wanted.is_empty() && normalized(name) == wanted)
        .collect();
    match matches[..] {
        [(_, agent)] => Ok(agent),
        [] => Err(format!(
            "Agent type '{given}' not found. Available agents: {}",
            names(types).join(", ")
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

/// The tools a declared list gives a sub-agent, in declared order and each once: the entries
/// whose tool name, rule content aside, is one of `inventory`, the tools a sub-agent of this
/// Session can have.
fn resolve(declared: &[String], inventory: &[&'static str]) -> Vec<&'static str> {
    let mut tools = Vec::new();
    for entry in declared {
        let name = tool_name(entry);
        if let Some(tool) = inventory.iter().find(|tool| **tool == name) {
            if !tools.contains(tool) {
                tools.push(*tool);
            }
        }
    }
    tools
}

fn zero_tools(agent: &Agent, entries: &[String]) -> String {
    let (unavailable, unrecognized): (Vec<_>, Vec<_>) = entries
        .iter()
        .map(String::as_str)
        .partition(|entry| tool_name(entry) == SPEC.name);
    let reasons = [
        ("unrecognized", unrecognized),
        ("not available to subagents", unavailable),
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

fn restrict(child: &mut super::Judgement, file: &Agent, shell: bool) -> Result<(), String> {
    for tool in &super::TOOLS {
        if file.disallows(tool.name) && !child.agent_exclusions.contains(&tool.name) {
            child.agent_exclusions.push(tool.name);
        }
    }
    let entries = match &file.tools {
        Tools::All => &file.disallowed_tools,
        Tools::Invalid(text) => return Err(zero_tools(file, std::slice::from_ref(text))),
        Tools::Only(declared) => {
            let inventory: Vec<_> = (child.offered(shell).iter())
                .chain(&child.pool())
                .map(|tool| tool.name)
                .collect();
            child.agent_tools = Some(resolve(declared, &inventory));
            declared
        }
    };
    // ToolSearch itself disappears when the restricted pool has no deferred tool.
    if !entries.is_empty() && child.offered(shell).is_empty() {
        return Err(zero_tools(file, entries));
    }
    Ok(())
}

pub(super) fn valid(call: &ToolUse) -> bool {
    call.text("description").is_some()
        && call.text("prompt").is_some()
        && call.input.iter().all(|(key, value)| match key.as_str() {
            "description" | "prompt" | "subagent_type" => value.is_string(),
            "run_in_background" => value.is_boolean(),
            _ => false,
        })
}

fn hand_back(text: &str, id: &str, usage: &Usage, calls: usize, started: Instant) -> String {
    // chunk-4zpg8dzx.js (totalTokens:Se) uses the last metered reply.
    // chunk-sgwgm3b0.js (MU) includes the cache reads and writes in its input.
    let tokens = usage.input_tokens
        + usage.cache_creation_input_tokens
        + usage.cache_read_input_tokens
        + usage.output_tokens;
    let indented = text.replace('\n', "\n  ");
    let elapsed = started.elapsed().as_millis();
    format!("[Subagent hand-back] The sub-agent has finished. Its final message follows, indented. The user has not seen it.\n  {indented}\nagentId: {id}\n<usage>subagent_tokens: {tokens}\ntool_uses: {calls}\nduration_ms: {elapsed}</usage>")
}

pub(super) fn run<E: Effects>(
    actions: &mut Actions<E>,
    call: &ToolUse,
    grant: Grant,
    send: &mut dyn FnMut(TurnRequest<'_>) -> Result<Reply, TurnError>,
    cancel: &Cancel,
    denials: &mut Vec<ToolUse>,
    before: &mut super::BeforeTool<'_>,
) -> Result<(ToolResult, Report), TurnError> {
    let refused = |text: String| Ok((ToolResult::not_run(&call.id, text), Report::Refused));
    let given = call.text("subagent_type").unwrap_or(GENERAL);
    let file = match find(&actions.agents.file_agents, given) {
        Ok(file) => file.cloned(),
        Err(text) => return refused(text),
    };
    match call.input.get("run_in_background") {
        Some(value) if value == true => {
            return refused(
                "Background sub-agents are not available. Call Agent without run_in_background."
                    .into(),
            )
        }
        Some(_) => actions.agents.stats.foreground += 1,
        None => actions.agents.stats.unset += 1,
    }
    let stats = &mut actions.agents.stats;
    let name = file.as_ref().map_or(GENERAL, |file| file.name.as_str());
    match stats.by_type.iter_mut().find(|(known, _)| known == name) {
        Some((_, launches)) => *launches += 1,
        None => stats.by_type.push((name.to_owned(), 1)),
    }
    let started = Instant::now();
    let agent = AgentTurn::new(format!("a{:016x}", RandomState::new().hash_one(started)));
    let prompt = call.text("prompt").expect("validated Agent prompt");
    let limit = actions.agents.max_turns;
    let shell = actions.has_shell();
    let mut context = actions.agents.context.clone();
    let mut child = actions.judged().clone();
    child.agents = Scope::Child(Vec::new());
    child.mcp_tools.clear();
    if let Some(file) = &file {
        if let Err(text) = restrict(&mut child, file, shell) {
            actions.agents.stats.failed += 1;
            return refused(text);
        }
        if let Some(main) = context.system.get_mut(2) {
            main.text = match file.instructions.as_str() {
                "" => FRAME.to_owned(),
                body => format!("{body}\n\n{FRAME}"),
            };
        }
    }
    if !child.offered(shell).iter().any(|tool| tool.name == "Bash") {
        let attribution = attribution_reminder();
        context
            .reminders
            .retain(|reminder| *reminder != attribution);
    }
    if let Some(environment) = &mut context.environment {
        child.append_listings(environment, child.announcement().as_deref());
    }
    let context = Arc::new(context);
    let child = Arc::new(Mutex::new(child));
    // Preserve the stale-write checks, but a file in the parent's context must
    // still be read in full here. Child reads cannot authorize a later parent write.
    let parent = std::mem::replace(&mut actions.judgement, child.clone());
    let reads = actions.read.clone();
    actions.compact_reads();
    let profile = actions.plan_profile.take();
    let mut rounds = 0;
    let mut calls = 0;
    let mut last = Usage::default();
    let result = run_with_hooks(
        actions,
        &[Message::User(prompt.to_owned())],
        &mut |request| {
            let (messages, tools, context, turn) = match request {
                TurnRequest::Conversation(wire, ..) => {
                    if limit == Some(rounds) {
                        return Err(TurnError::Invalid(format!(
                            "Error: Reached max turns ({rounds})"
                        )));
                    }
                    rounds += 1;
                    let mut inventory = judged(&child);
                    let tools = inventory.offered(shell);
                    inventory.agents = Scope::Child(tools.iter().map(|t| t.name).collect());
                    (wire.to_vec(), tools, context.clone(), Some(&agent))
                }
                TurnRequest::WebFetch(prompt) => (
                    vec![Message::User(prompt.into())],
                    Vec::new(),
                    Arc::default(),
                    None,
                ),
                TurnRequest::Isolated(..) => unreachable!("Agent is absent in a child"),
            };
            let reply = send(TurnRequest::Isolated(
                Request {
                    model: String::new(),
                    messages,
                    tools,
                    context,
                },
                turn,
            ))?;
            last = reply.usage.clone();
            Ok(reply)
        },
        &mut |_, _| Answer::Unanswerable,
        &mut |step, _| {
            if let Step::Answered(tool, _, report) = step {
                calls += 1;
                if matches!(report, Report::Denied | Report::RedirectionDenied(_)) {
                    denials.push(tool.clone());
                }
            }
        },
        cancel,
        &mut |_, _| Ok(()),
        before,
    );
    actions.judgement = parent;
    actions.read = reads;
    actions.plan_profile = profile;
    let result = match result {
        Err(TurnError::Interrupted) => return Err(TurnError::Interrupted),
        Ok(turn) if turn.stopped || cancel.is_cancelled() => {
            return Ok((
                ToolResult::not_run(&call.id, super::REJECTED),
                Report::Rejected,
            ))
        }
        Ok(turn) => {
            actions.agents.stats.completed += 1;
            ToolResult::ran(
                &call.id,
                hand_back(&turn.reply.text, &agent.id, &last, calls, started),
                None,
            )
        }
        Err(TurnError::Failed(reason) | TurnError::Invalid(reason)) => {
            actions.agents.stats.failed += 1;
            ToolResult::ran(
                &call.id,
                format!("The sub-agent ended without a final message: {reason}"),
                Some(true),
            )
        }
        Err(error) => return Err(error),
    };
    Ok((
        result,
        Report::Ran {
            grant,
            shell: None,
            change: None,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::agent::{agent, merged};

    fn declaring(name: &str, tools: &[&str]) -> Agent {
        let mut agent = agent(name, "Described");
        agent.tools = Tools::Only(tools.iter().map(|tool| tool.to_string()).collect());
        agent
    }

    #[test]
    fn the_list_names_each_type_in_the_order_of_the_names() {
        assert_eq!(list(&[]), format!("{HEADING}\n{GENERAL_LINE}"));
        let agents = merged(
            vec![agent("Zeta", "Last"), agent("alpha", "First")],
            vec![declaring("probe-agent", &["Read", "Bogus", "Bash(git *)"])],
        );
        let expected = [
            HEADING,
            "- alpha: First (Tools: All tools)",
            GENERAL_LINE,
            "- probe-agent: Described (Tools: Read, Bogus, Bash(git *))",
            "- Zeta: Last (Tools: All tools)",
        ];
        assert_eq!(list(&agents), expected.join("\n"));
    }

    #[test]
    fn a_file_agent_named_general_purpose_replaces_the_built_in_type() {
        let agents = [declaring(GENERAL, &["Read"])];
        assert_eq!(
            list(&agents),
            format!("{HEADING}\n- general-purpose: Described (Tools: Read)")
        );
        assert_eq!(find(&agents, GENERAL), Ok(Some(&agents[0])));
        assert_eq!(find(&[], GENERAL), Ok(None));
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
        assert_eq!(
            find(&agents, "probe_agent").unwrap().unwrap().description,
            "Lined"
        );
        assert_eq!(
            find(&agents, "HELPER").unwrap().unwrap().description,
            "Helps"
        );
        assert_eq!(find(&agents, "General Purpose"), Ok(None));
        assert_eq!(
            find(&agents, "ProbeAgent").unwrap_err(),
            "Agent type 'ProbeAgent' is ambiguous \u{2014} matches probe-agent, probe_agent. \
             Use the exact name: probe-agent or probe_agent"
        );
        for given in ["nope", "", "--"] {
            assert_eq!(
                find(&agents, given).unwrap_err(),
                format!(
                    "Agent type '{given}' not found. Available agents: general-purpose, Helper, \
                     probe-agent, probe_agent"
                )
            );
        }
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
}
