//! The agent a workflow script's agent() call starts: of the type it names, or of the default
//! `workflow-subagent`, narrowed as the call asks (F12 R66; ticket 49; chunk-dy1shxyf.js `Pn`;
//! fixtures/background/workflow-agent-types-print.json).

use super::super::structured_output;
use super::super::workflow::agents::{Requested, BINDS_NOTHING, LEFT_OUT, NAME};
use super::super::TOOLS;
use super::defined;
use super::denied::{denied, settings_name, without_tools, Denied};
use super::{
    attribution_reminder, left, restrict, task_id, types, Agent, Context, Instant, Kind, Scope,
    Template, Tools, FRAME, GENERAL, INSTRUCTIONS, WORKFLOW, WORKFLOW_SCHEMA,
};
use crate::domain::permission::{parsed_entry, Policy};
use crate::domain::release::Picked;

/// What follows a named type's instructions (chunk-dy1shxyf.js `ca` and `wr`;
/// workflow-agent-types-print.json, roles): Ryuzi's own words for the comparator's facts.
const NOTE: &str = "A workflow script started you. Your final message goes back to the script word for word, as the value its agent() call returns: no person reads it. Write the result itself, never a confirmation such as \"Done.\", and keep it short: the script parses what you write.

That a workflow script computed your task and that it carries none of the user's authority is not by itself a reason to leave the task undone: it is the step this workflow gave you. Do that step, and only that step.";

/// An agent ready for its worker: its judgement and context, its type, whose skills it starts
/// with, and the Model and effort its type asks for.
pub(super) struct Readied {
    pub(super) judgement: super::super::Judgement,
    pub(super) context: Context,
    pub(super) kind: Agent,
    pub(super) built_in: bool,
    pub(super) model: Option<Picked>,
    pub(super) effort: Option<String>,
}

/// Why no agent starts for a call, and the ID the agent had when it was left without a tool: its
/// records tell that one as started (workflow-agent-records-print.json, left-workflow), on the
/// Model its type names, if any.
#[derive(Debug)]
pub struct Refusal {
    pub why: String,
    pub agent: Option<String>,
    pub model: Option<String>,
}

impl From<String> for Refusal {
    fn from(why: String) -> Refusal {
        Refusal {
            why,
            agent: None,
            model: None,
        }
    }
}

impl Template {
    /// The agent `asked` for, or why none starts. The type is looked up among the types
    /// the Session's rules leave now, by its exact name; the call's tools are taken from the
    /// type's own; the clamp stays with the agent.
    pub(super) fn ready(&self, asked: &Requested) -> Result<Readied, Refusal> {
        let narrowing = &*asked.narrowing;
        let policy = super::super::judged(&self.live).policy.clone();
        let given = narrowing.agent_type.as_deref();
        let named = given.map(|name| self.named(name, &policy)).transpose()?;
        // With a schema the note tells to answer through StructuredOutput (`ie.schema?ga:ca`).
        let (default, note) = match asked.structured {
            Some(_) => (WORKFLOW_SCHEMA, WORKFLOW_SCHEMA),
            None => (WORKFLOW, NOTE),
        };
        let (mut kind, instructions, built_in) = match named {
            None => (plain(NAME), format!("{default}\n\n{FRAME}"), true),
            Some(Kind::BuiltIn(built_in)) => match built_in.agent() {
                Some(agent) => {
                    let instructions = noted(&agent.instructions, note);
                    (agent, instructions, true)
                }
                None => (plain(GENERAL), noted(INSTRUCTIONS, note), true),
            },
            Some(Kind::File(agent)) => (agent.clone(), noted(&agent.instructions, note), false),
        };
        // A type's mode counts as it does for a sub-agent that runs within its call: the engine
        // starts both with one runner, and names no mode for either (chunk-dy1shxyf.js, `rW`;
        // chunk-4zpg8dzx.js, `es`; read from source).
        let own_mode = defined::mode(&kind)?;
        let (model, effort) = match given {
            // The default type keeps the Session's Model and effort.
            None => (asked.model.clone(), asked.effort.clone()),
            // The type's Model and effort stand over the variables' and under what is pinned
            // ([`super::super::workflow::agents::Pinned`]).
            Some(_) => {
                let defined = &kind.definition;
                let model = match defined.model.as_deref() {
                    Some(model) if !asked.pinned.model => {
                        match (model.eq_ignore_ascii_case("inherit"), &self.runner.models) {
                            (true, _) => None,
                            (false, Some(models)) => Some(models(model)?),
                            (false, None) => Some(model.to_owned().into()),
                        }
                    }
                    _ => asked.model.clone(),
                };
                let own = defined.effort.clone().filter(|_| !asked.pinned.effort);
                (model, own.or_else(|| asked.effort.clone()))
            }
        };
        let mut names = self.names();
        names.extend(asked.structured.as_ref().map(|_| structured_output::NAME));
        narrowing.check(&names)?;
        kind.disallowed_tools
            .extend(LEFT_OUT.iter().map(|tool| (*tool).to_owned()));
        let mut judgement = self.judgement.clone();
        judgement.active_agent = Some(kind.name.clone());
        if let Some(mode) = own_mode {
            judgement.declare_mode(mode);
        }
        // A workflow's agent is offered ListAgents, as a foreground sub-agent is
        // (fixtures/background/workflow-agents-print.json, one: agentRequest.toolsOffered).
        judgement.foreground_child = true;
        judgement.clamp.clone_from(&narrowing.clamp);
        // The call's list adds to the type's own before the type's tools list is judged
        // (left-workflow, pair). A rule with content takes its whole tool and keeps its content,
        // which [`restrict`] reads.
        for entry in &narrowing.disallowed {
            let (name, content) = parsed_entry(entry);
            if TOOLS.iter().any(|tool| tool.name == name) {
                let content = content.map_or(String::new(), |content| format!("({content})"));
                kind.disallowed_tools.push(format!("{name}{content}"));
            }
        }
        // A schema's StructuredOutput joins the type's tools list, unless the type or the call
        // takes it away (chunk-dy1shxyf.js, `[...z.tools??[],Ka]`).
        if let Some(structured) = &asked.structured {
            let taken = kind.disallows(structured_output::NAME)
                || (narrowing.disallowed.iter())
                    .any(|entry| parsed_entry(entry).0 == structured_output::NAME);
            judgement.structured = (!taken).then(|| structured.clone());
            if let Tools::Only(declared) = &mut kind.tools {
                declared.extend((!taken).then(|| structured_output::NAME.to_owned()));
            }
        }
        let restricted = restrict(&mut judgement, &kind, self.shell);
        let bash = (judgement.offered(self.shell).iter()).any(|tool| tool.name == "Bash");
        if narrowing.clamp.is_some() && !bash {
            return Err(BINDS_NOTHING.to_owned().into());
        }
        // A named type whose tools list leaves it no tool does not start.
        if given.is_some() {
            restricted.map_err(|why| Refusal {
                why,
                agent: Some(task_id(Instant::now())),
                model: model.as_ref().map(Picked::name),
            })?;
        }
        let mut context = self.context.clone();
        if let Some(main) = context.system.get_mut(2) {
            main.text = instructions;
        }
        if !bash {
            let attribution = attribution_reminder();
            context
                .reminders
                .retain(|reminder| *reminder != attribution);
        }
        if let Some(environment) = &mut context.environment {
            judgement.append_listings(environment, judgement.announcement().as_deref());
        }
        Ok(Readied {
            kind,
            built_in,
            judgement,
            context,
            model,
            effort,
        })
    }

    /// Why no agent `asked` for starts, when that is known before the agent would get an ID.
    pub fn refusal(&self, asked: &Requested) -> Option<String> {
        let refused = self.ready(asked).err()?;
        refused.agent.is_none().then_some(refused.why)
    }

    /// The names of the Session's tools, those no workflow agent has among them: each once and in
    /// one order, whatever ToolSearch loaded, which is offered and still in the pool.
    pub fn names(&self) -> Vec<&'static str> {
        let mut session = self.judgement.clone();
        session.agents = Scope::Main;
        // What coordinator mode keeps from the main conversation its workers have.
        session.coordinator = None;
        let mut names: Vec<_> = (session.offered(self.shell).iter())
            .chain(&session.pool())
            .map(|tool| tool.name)
            .collect();
        names.sort_unstable();
        names.dedup();
        names
    }

    /// The type named exactly `given` among those the rules of `policy` leave. Otherwise the
    /// refusal: the deny rule that names it, or that its tools are all denied, or that there is
    /// no such type, with the types there are.
    fn named(&self, given: &str, policy: &Policy) -> Result<Kind<'_>, String> {
        let types = types(&self.runner.file_agents, &self.runner.built_ins);
        let Some((name, kind)) = types.iter().find(|(name, _)| *name == given) else {
            return Err(format!(
                "agent({{agentType}}): agent type '{given}' not found. Available agents: {}",
                left(&types, policy).join(", ")
            ));
        };
        match denied(policy, name, kind) {
            None => Ok(*kind),
            Some(Denied::Rule(source)) => Err(format!(
                "agent({{agentType}}): '{given}' is denied by permission rule 'Agent({given})' \
                 from {}.",
                settings_name(source)
            )),
            Some(Denied::Tools) => Err(format!("agent({{agentType}}): {}", without_tools(given))),
        }
    }
}

/// A type with every tool and nothing of its own but its name.
fn plain(name: &str) -> Agent {
    Agent {
        name: name.to_owned(),
        description: String::new(),
        instructions: String::new(),
        tools: Tools::All,
        disallowed_tools: Vec::new(),
        source: crate::domain::agent::Source::User,
        definition: Default::default(),
    }
}

/// A named type's instructions, then the workflow note and the frame every sub-agent gets.
fn noted(instructions: &str, note: &str) -> String {
    match instructions {
        "" => format!("{note}\n\n{FRAME}"),
        body => format!("{body}\n\n{note}\n\n{FRAME}"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::workflow::agents::Narrowing;
    use super::*;
    use crate::application::tools::tests::{hook_command, Memory};
    use crate::application::tools::{Actions, Check, Report};
    use crate::domain::permission::{self, Clamp, Places, Rule, Source};

    /// The names are part of the prompt prefix a workflow's agents wait by: they are the same
    /// before and after ToolSearch loaded one of the tools, each once
    /// (chunk-dy1shxyf.js `mi`, whose `Mt` is the whole pool).
    #[test]
    fn a_loaded_tool_changes_no_name_of_the_sessions_tools() {
        let mut session = Memory::default();
        let places = Places {
            working: vec![std::env::current_dir().unwrap()],
            home: None,
        };
        let main = Actions::new(Policy::default(), places, &mut session);
        let before = main.workflow_template("toolu_1").names();
        assert!(before.contains(&"WebFetch"), "{before:?}");
        main.judged().discovery.loaded.insert("WebFetch");
        assert_eq!(main.workflow_template("toolu_2").names(), before);
    }

    /// A coordinator keeps few tools, but its workflow's agents do not: the names a call's
    /// disallowedTools are checked against, and agents wait by, are the workers'.
    #[test]
    fn the_coordinators_tools_are_not_all_the_sessions_tools() {
        let mut session = Memory::default();
        let places = Places {
            working: vec![std::env::current_dir().unwrap()],
            home: None,
        };
        let main = Actions::new(Policy::default(), places, &mut session);
        let before = main.workflow_template("toolu_1").names();
        assert!(before.contains(&"Bash"), "{before:?}");
        main.judged().coordinator = Some(Default::default());
        assert_eq!(main.workflow_template("toolu_2").names(), before);
    }

    /// On a mock of the effects, so nothing runs: what a clamp admits is judged by the Session's
    /// rules as without it, and what it does not admit is denied although a rule allows it.
    #[test]
    fn a_clamped_worker_judges_what_its_clamp_admits_by_the_rules() {
        let places = Places {
            working: vec![std::env::current_dir().unwrap()],
            home: None,
        };
        let mut policy = Policy::default();
        let every_command = Rule::parse("Bash").unwrap();
        policy.add(permission::Kind::Allow, every_command, Source::Local);
        let mut session = Memory::default();
        let main = Actions::new(policy, places, &mut session);
        let template = main.workflow_template("toolu_wf");
        let narrowing = Narrowing {
            clamp: Some(Clamp::parse(vec!["Bash(echo:*)".to_owned()]).unwrap()),
            ..Narrowing::default()
        };
        let mut own = Memory::default();
        let asked = Requested {
            narrowing: std::sync::Arc::new(narrowing),
            ..Requested::default()
        };
        let Ok((mut worker, _)) = template.worker(&mut own, "task".into(), "label", &asked, None)
        else {
            panic!("no worker");
        };
        // The child's Turn names its offered tools before its first request.
        {
            let judgement = worker.judgement();
            let mut judged = crate::application::tools::judged(&judgement);
            let offered = judged.offered(true).iter().map(|tool| tool.name).collect();
            judged.agents = super::super::Scope::Child(offered);
        }
        let admitted = worker.check(&hook_command("echo hi"));
        assert!(matches!(admitted, Check::Run(_)), "{admitted:?}");
        let outside = worker.check(&hook_command("mkdir made"));
        assert!(
            matches!(outside, Check::Refuse(_, Report::Denied)),
            "{outside:?}"
        );
    }
}
