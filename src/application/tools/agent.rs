//! A foreground Agent reuses the Turn loop, with its own messages and tool discovery.
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use super::{
    judged, run_with_hooks, Actions, Answer, Cancel, Effects, Grant, Message, Reply, Report, Step,
    ToolResult, ToolSpec, ToolUse, TurnError, TurnRequest,
};
use crate::application::chat::{AgentTurn, Request};
use crate::domain::context::Context;
use crate::domain::turn::Usage;

pub(super) const SPEC: ToolSpec = ToolSpec {
    name: "Agent",
    description: r#"Starts a sub-agent: a separate conversation with the same Model that works on one task with its own tools and gives back one final answer. The sub-agent sees nothing of this conversation, only the prompt you write, so put everything it needs into the prompt: the goal, what you already know or have ruled out, the files or names to start from, and the form of the answer you want back. Use it for work of many steps whose intermediate output you do not need here, such as a search across many files or a question with several places to look. Do the work yourself when it is a few tool calls or when you already know where to look. The agent types that can be started are listed in this conversation, one per line as "- name: description"; give one as subagent_type, or leave it out for general-purpose. The call returns when the sub-agent has finished. Its result holds the sub-agent's final answer, which the user does not see: say what matters from it in your own reply, and check it before you rely on it. The sub-agent's tool calls fall under the same permission rules as yours."#,
    schema: r#"{"type":"object","properties":{"description":{"type":"string","description":"Three to five words that name the task"},"prompt":{"type":"string","description":"The task for the sub-agent, complete in itself"},"subagent_type":{"type":"string","description":"The agent type to start, as listed; general-purpose when left out"},"run_in_background":{"type":"boolean","description":"Leave out or give false: the call waits for the sub-agent's answer. true is not available and is refused"}},"required":["description","prompt"],"additionalProperties":false}"#,
};

pub(super) const LIST: &str = "Agent types the Agent tool can start:
- general-purpose: For a task of many steps that needs searching, reading and running commands: a question to research across the code, something to find, or a self-contained piece of work to carry out.";
const INSTRUCTIONS: &str = "You are a sub-agent: another conversation started you to carry out one task, which is the first message below. You see nothing of that conversation, and the user does not read what you write. Your last message is handed back to the conversation that started you, as the result of its call.

Do the task and nothing beside it. Use your tools to find things out instead of guessing: search before you read, read before you change, and check what you changed. Do not ask a question and wait for an answer: nobody answers. When something is unclear, take the reading that fits the task best and say in your answer which one you took.

Change files, or run commands that change something, only when the task asks for it: a task that asks a question is answered without changes. A tool call that was refused stays refused: do not try another way to the same effect, and report the refusal.

End with one final message that stands on its own: first the answer or the outcome, then what supports it, with absolute file paths and line numbers where they help, then what you could not do or did not verify. Leave out the story of how you got there. Write plain text, without headings, unless the task asks for a form.";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) enum Scope {
    #[default]
    Disabled,
    Main,
    /// The exact names sent with the request this reply answers. A discovery
    /// in the same reply can only change the next request's offer.
    Child(Vec<&'static str>),
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub foreground: usize,
    pub unset: usize,
    pub completed: usize,
    pub failed: usize,
}

#[derive(Default)]
pub struct Runner {
    context: Context,
    max_turns: Option<usize>,
    pub stats: Stats,
}

impl<E: Effects> Actions<E> {
    /// Start from the launch context, before prompt notices, hooks and Session history.
    pub fn enable_agents(&mut self, context: &Context, max_turns: Option<usize>) {
        let mut context = context.clone();
        if let Some(main) = context.system.get_mut(2) {
            INSTRUCTIONS.clone_into(&mut main.text);
        }
        self.judged().agents = Scope::Main;
        self.agents = Runner {
            context,
            max_turns,
            stats: Stats::default(),
        };
    }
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
    if let Some(name) = call
        .text("subagent_type")
        .filter(|name| *name != "general-purpose")
    {
        return refused(format!(
            "Agent type '{name}' is not available. Available agent types: general-purpose"
        ));
    }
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
    let started = Instant::now();
    let agent = AgentTurn::new(format!("a{:016x}", RandomState::new().hash_one(started)));
    let prompt = call.text("prompt").expect("validated Agent prompt");
    let limit = actions.agents.max_turns;
    let mut context = actions.agents.context.clone();
    let mut child = actions.judged().clone();
    child.agents = Scope::Child(Vec::new());
    child.mcp_tools.clear();
    if let Some(environment) = &mut context.environment {
        child.append_listings(environment, child.announcement().as_deref());
    }
    let context = Arc::new(context);
    let child = Arc::new(Mutex::new(child));
    let shell = actions.has_shell();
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
