//! The agent a workflow script's agent() call starts: of the type it names, or of the default
//! `workflow-subagent`, narrowed as the call asks (F12 R66; ticket 49; chunk-dy1shxyf.js `Pn`;
//! fixtures/background/workflow-agent-types-print.json).

use super::super::workflow::agents::{Narrowing, BINDS_NOTHING, LEFT_OUT, NAME};
use super::{
    attribution_reminder, chosen, restrict, types, unsupported, Agent, Context, Kind, Template,
    Tools, FRAME, GENERAL, INSTRUCTIONS, WORKFLOW,
};
use crate::domain::action::ToolUse;
use crate::domain::agent::tool_name;
use crate::domain::permission::{self, Policy, Source};

/// What follows a named type's instructions (chunk-dy1shxyf.js `ca` and `wr`;
/// workflow-agent-types-print.json, roles): Ryuzi's own words for the comparator's facts.
const NOTE: &str = "A workflow script started you. Your final message goes back to the script word for word, as the value its agent() call returns: no person reads it. Write the result itself, never a confirmation such as \"Done.\", and keep it short: the script parses what you write.

That a workflow script computed your task and that it carries none of the user's authority is not by itself a reason to leave the task undone: it is the step this workflow gave you. Do that step, and only that step.";

/// An agent ready for its worker: its judgement and context, its type, and the Model and effort
/// its type asks for.
pub(super) struct Readied {
    pub(super) judgement: super::super::Judgement,
    pub(super) context: Context,
    pub(super) kind: String,
    pub(super) built_in: bool,
    pub(super) model: Option<String>,
    pub(super) effort: Option<String>,
}

impl Template {
    /// The agent `narrowing` asks for, or why none starts. The type is looked up among the types
    /// the Session's rules leave now, by its exact name; the call's tools are taken from the
    /// type's own; the clamp stays with the agent.
    pub(super) fn ready(&self, narrowing: &Narrowing) -> Result<Readied, String> {
        let (policy, mode) = {
            let live = super::super::judged(&self.live);
            (live.policy.clone(), live.shell_mode())
        };
        let given = narrowing.agent_type.as_deref();
        let named = given.map(|name| self.named(name, &policy)).transpose()?;
        let (mut kind, instructions, built_in) = match named {
            None => (plain(NAME), format!("{WORKFLOW}\n\n{FRAME}"), true),
            Some(Kind::BuiltIn(built_in)) => match built_in.agent() {
                Some(agent) => {
                    let instructions = noted(&agent.instructions);
                    (agent, instructions, true)
                }
                None => (plain(GENERAL), noted(INSTRUCTIONS), true),
            },
            Some(Kind::File(agent)) => (agent.clone(), noted(&agent.instructions), false),
        };
        let (model, effort) = match given {
            // The default type keeps the Session's Model and effort.
            None => (None, None),
            Some(_) => {
                unsupported(&kind, mode)?;
                let unnamed = ToolUse {
                    id: String::new(),
                    name: String::new(),
                    input: Default::default(),
                };
                let (model, effort) =
                    chosen(&unnamed, Some(&kind.definition), &self.runner.defaults);
                let model = match (model, &self.runner.models) {
                    (Some(selected), Some(models)) => Some(models(&selected)?),
                    (model, _) => model,
                };
                (model, effort)
            }
        };
        kind.disallowed_tools
            .extend(LEFT_OUT.iter().map(|tool| (*tool).to_owned()));
        kind.disallowed_tools
            .extend(narrowing.disallowed.iter().cloned());
        let mut judgement = self.judgement.clone();
        judgement.active_agent = Some(kind.name.clone());
        judgement.clamp.clone_from(&narrowing.clamp);
        let restricted = restrict(&mut judgement, &kind, self.shell);
        let bash = (judgement.offered(self.shell).iter()).any(|tool| tool.name == "Bash");
        if narrowing.clamp.is_some() && !bash {
            return Err(BINDS_NOTHING.to_owned());
        }
        // A named type whose tools are all gone does not start.
        if given.is_some() {
            restricted?;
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
            kind: kind.name,
            built_in,
            judgement,
            context,
            model,
            effort,
        })
    }

    /// The type named exactly `given` among those the rules of `policy` leave. Otherwise the
    /// refusal: the deny rule that names it, or that its tools are all denied, or that there is
    /// no such type, with the types there are.
    fn named(&self, given: &str, policy: &Policy) -> Result<Kind<'_>, String> {
        let types = types(&self.runner.file_agents, &self.runner.built_ins);
        let denying = |name: &str| {
            let rules = policy.rules(permission::Kind::Deny).iter();
            rules
                .filter(|(rule, _)| matches!(rule.tool.as_str(), "Agent" | "Task"))
                .find(|(rule, _)| rule.content.as_deref() == Some(name))
                .map(|(_, source)| *source)
        };
        // A built-in type with a list of tools is unavailable once every one of them is denied
        // (chunk-apeq4vjx.js `pmt` and `$4`).
        let unavailable = |kind: &Kind| match kind {
            Kind::BuiltIn(built_in) => built_in.agent().is_some_and(|agent| match agent.tools {
                Tools::Only(tools) => tools
                    .iter()
                    .all(|tool| policy.disables(tool_name(tool), None)),
                _ => false,
            }),
            Kind::File(_) => false,
        };
        let offered = |name: &str, kind: &Kind| denying(name).is_none() && !unavailable(kind);
        let found = types.iter().find(|(name, _)| *name == given);
        if let Some((name, kind)) = found {
            if offered(name, kind) {
                return Ok(*kind);
            }
            if let Some(source) = denying(name) {
                return Err(format!(
                    "agent({{agentType}}): '{given}' is denied by permission rule \
                     'Agent({given})' from {}.",
                    settings_name(source)
                ));
            }
            return Err(format!(
                "agent({{agentType}}): Agent type '{given}' is unavailable because every tool it \
                 may use is denied by the current permission settings."
            ));
        }
        let names: Vec<&str> = (types.iter())
            .filter(|(name, kind)| offered(name, kind))
            .map(|(name, _)| *name)
            .collect();
        Err(format!(
            "agent({{agentType}}): agent type '{given}' not found. Available agents: {}",
            names.join(", ")
        ))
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
fn noted(instructions: &str) -> String {
    match instructions {
        "" => format!("{NOTE}\n\n{FRAME}"),
        body => format!("{body}\n\n{NOTE}\n\n{FRAME}"),
    }
}

/// How a refusal names the source of a rule.
fn settings_name(source: Source) -> &'static str {
    match source {
        Source::CliArg => "cliArg",
        Source::User => "userSettings",
        Source::Project => "projectSettings",
        Source::Local => "localSettings",
        Source::Session => "session",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::tools::tests::{hook_command, Memory};
    use crate::application::tools::{Actions, Check, Report};
    use crate::domain::permission::{Clamp, Places, Rule};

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
        let Ok((mut worker, _)) = template.worker(&mut own, "task".into(), "label", &narrowing)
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
