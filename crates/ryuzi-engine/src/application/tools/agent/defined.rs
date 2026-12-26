//! What a `--agents` definition sets for the sub-agents of its type beside their instructions and
//! tools: the permission mode they run in and the skills they start with (F12 R14; ticket 76;
//! fixtures/background/agent-options-print.json, m2-permissionMode and m2-skills). A type with a
//! hook starts none, since Ryuzi does not run a definition's hooks yet.

use std::collections::HashSet;

use super::super::{judged, Judgement};
use super::{Actions, Agent, Content, Effects, Entrypoint, Message, Mode, SharedJudgement};
use crate::domain::permission::{self, DeclaredMode};

/// How many skills a definition gives at most (chunk-4zpg8dzx.js, read from source).
const MOST_SKILLS: usize = 32;

/// The permission mode the definition of `agent` names, if any, or why a call of its type starts
/// no sub-agent: it has a hook, or the mode it names is none.
pub(super) fn mode(agent: &Agent) -> Result<Option<DeclaredMode>, String> {
    let defined = &agent.definition;
    if defined.hooks {
        return Err(not_applied(agent, "hooks"));
    }
    let Some(named) = &defined.permission_mode else {
        return Ok(None);
    };
    match DeclaredMode::parse(named) {
        Some(mode) => Ok(Some(mode)),
        None => Err(format!(
            "Agent type '{}' was not started: its definition sets permissionMode to '{named}', which is not a permission mode. Name one of default, acceptEdits, plan, dontAsk and bypassPermissions in --agents, or take permissionMode out of the definition, to run this type.",
            agent.name
        )),
    }
}

/// Refuses a call of a type whose `--agents` definition sets a member that is not applied to the
/// agent it starts, a teammate or a workflow's agent, and that would otherwise run unrestricted:
/// a permission mode other than `mode`, the one the agent runs in, or a hook (ruling 05).
pub(super) fn unsupported(agent: &Agent, mode: Mode) -> Result<(), String> {
    let defined = &agent.definition;
    match &defined.permission_mode {
        Some(named) if Mode::parse(named) != Some(mode) => {
            Err(not_applied(agent, "permissionMode"))
        }
        _ if defined.hooks => Err(not_applied(agent, "hooks")),
        _ => Ok(()),
    }
}

fn not_applied(agent: &Agent, member: &str) -> String {
    format!(
        "Agent type '{}' was not started: its definition sets {member}, which is not supported yet for a sub-agent. Take {member} out of the definition in --agents to run this type.",
        agent.name
    )
}

/// What the conversation of a sub-agent of the type `agent`, whose call gives `prompt`, starts
/// with, sent as one message: the prompt, then the tags and the body of each skill the definition
/// names, once each. Empty when it gives none. A name that is no skill the Model can load is left
/// out (m-skills), and so is a skill the Session's rules deny, which the comparator checks for a
/// plugin's types alone.
pub(super) fn opening<E: Effects>(
    actions: &Actions<E>,
    agent: &Agent,
    prompt: &str,
) -> Vec<Message> {
    let (catalog, policy) = {
        let judged = actions.judged();
        match &judged.skills {
            Some((catalog, _)) => (catalog.clone(), judged.policy.clone()),
            None => return Vec::new(),
        }
    };
    let mut named = HashSet::new();
    let bodies = (agent.definition.skills.iter())
        .filter(|name| named.insert(name.as_str()))
        .take(MOST_SKILLS)
        .filter_map(|name| {
            let skill = catalog.preloaded(name, &agent.name)?;
            let denied = policy.skill_rule(permission::Kind::Deny, &skill.name);
            let body = match denied {
                None => (actions.expand_skill?)(skill, "").ok()?.body,
                Some(_) => return None,
            };
            Some((tags(name), body))
        });
    // Each skill is a message of its own in the comparator, which joins it to the one before it
    // with a line end.
    let mut texts: Vec<String> = Vec::new();
    for (tags, body) in bodies {
        if let Some(before) = texts.last_mut() {
            before.push('\n');
        }
        texts.extend([tags, body]);
    }
    if texts.is_empty() {
        return Vec::new();
    }
    let blocks = texts.into_iter().map(Content::Text).collect();
    vec![
        Message::User(format!("{prompt}\n")),
        Message::UserBlocks(blocks),
    ]
}

/// The tags before the body of the skill `name` (m2-skills).
fn tags(name: &str) -> String {
    let name = name.replace('<', "&lt;");
    format!(
        "<command-message>{name}</command-message>\n<command-name>{name}</command-name>\n\
         <skill-format>true</skill-format>"
    )
}

/// Whether the sub-agent of `judgement`, or one that started it, runs in a mode a definition
/// names, so that it cannot run on the Session's own judgement.
pub(super) fn has_own_mode(judgement: &SharedJudgement) -> bool {
    !judged(judgement).declared_modes.is_empty()
}

impl Judgement {
    /// Puts this sub-agent, which starts in the mode of the conversation that starts it, in the
    /// mode `declared` its definition names, where that conversation's mode lets it.
    pub(super) fn declare_mode(&mut self, declared: DeclaredMode) {
        self.declared_modes.push(declared);
        self.enter(declared);
    }

    /// Puts this sub-agent back in its own mode, from the one the Session is in now: the modes
    /// the definitions name take turns, from the outermost sub-agent to this one.
    pub(in crate::application::tools) fn enter_declared_modes(&mut self) {
        self.asks_nobody = false;
        let modes = std::mem::take(&mut self.declared_modes);
        modes.iter().for_each(|declared| self.enter(*declared));
        self.declared_modes = modes;
    }

    /// The rules stay the Session's own in every mode (chunk-4zpg8dzx.js, `es`; chunk-apeq4vjx.js,
    /// `lao`, which changes the mode alone).
    fn enter(&mut self, declared: DeclaredMode) {
        let current = self.shell_mode();
        let mode = declared.within(current);
        if mode == Mode::Plan {
            // Another Session it writes to does not take it for one that could bypass
            // ([`crate::domain::cross_session::Class`]).
            self.policy.bypass_available = false;
        }
        if mode == current {
            // One in plan mode whose definition names dontAsk plans on, and asks nobody.
            let silent = declared == DeclaredMode::Mode(Mode::DontAsk);
            self.asks_nobody |= silent && mode == Mode::Plan;
        } else if mode == Mode::Plan && self.entrypoint == Entrypoint::Shell {
            // As the shell plans (ADR 0041), with no plan file: that one is the Session's.
            self.plan = Default::default();
            self.plan.active = true;
            self.policy.mode = Mode::Default;
        } else {
            self.policy.mode = mode;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::permission::{Kind, Places, Policy, Rule, Source};
    use super::super::super::tests::{call, places, reply, Memory};
    use super::super::super::{Check, ClientCapabilities, Grant, Report};
    use super::super::{prepare, run, run_with_questions};
    use super::super::{Answer, Cancel, Child, Scope, ToolUse, TurnRequest};
    use super::*;
    use crate::domain::agent::agent;
    use crate::domain::command::{Catalog, Command, Origin, PromptFile, SkillError, SkillPrompt};
    use std::path::Path;

    const MODES: [Mode; 5] = [
        Mode::Default,
        Mode::AcceptEdits,
        Mode::Plan,
        Mode::DontAsk,
        Mode::BypassPermissions,
    ];
    const CLIENTS: [Entrypoint; 2] = [Entrypoint::Print, Entrypoint::Shell];

    /// A type named after the mode its definition names.
    fn naming(mode: &str) -> Agent {
        let mut agent = agent(mode, "Described");
        agent.definition.permission_mode = Some(mode.to_owned());
        agent
    }

    /// A Session in `mode` whose person answers questions, with a type for each mode.
    fn session(entrypoint: Entrypoint, mode: Mode, memory: &mut Memory) -> Actions<&mut Memory> {
        let mut policy = Policy::default();
        policy.mode = mode;
        policy.bypass_available = true;
        let mut actions = Actions::new(policy, places(), memory).for_client(
            ClientCapabilities {
                permission_question: true,
                ..ClientCapabilities::none()
            },
            entrypoint,
        );
        let types = MODES.iter().map(|mode| naming(mode.name()));
        let types = types.chain([naming("auto"), agent("plain", "Described")]);
        actions.enable_agents(&Default::default(), types.collect(), None);
        if entrypoint == Entrypoint::Shell {
            actions.set_shell_mode(mode);
        }
        actions
    }

    fn launched(actions: &mut Actions<&mut Memory>, kind: &str) -> Child {
        let input = format!(
            r#"{{"description":"Work","prompt":"Look.","subagent_type":"{kind}","run_in_background":false}}"#
        );
        prepare(actions, &call("a", "Agent", &input), &[], "", false).unwrap()
    }

    /// The Actions of `child` on a worker of its own, once a request offered it Write and Bash.
    fn working<'a>(
        actions: &mut Actions<&'a mut Memory>,
        child: &Child,
        memory: &'a mut Memory,
    ) -> Actions<&'a mut Memory> {
        let worker = actions.worker(memory, child, &Cancel::default());
        worker.judged().agents = Scope::Child(vec!["Write", "Bash"]);
        worker
    }

    fn write(file: &str) -> ToolUse {
        let input = serde_json::json!({"file_path": format!(r"D:\p\ws\{file}"), "content": "x"});
        call("w", "Write", &input.to_string())
    }

    /// What becomes of a Write in the Workspace.
    fn outcome(actions: &mut Actions<&mut Memory>, file: &str) -> &'static str {
        match actions.check(&write(file)) {
            Check::Run(_) => "runs",
            Check::Ask(_) => "asks",
            Check::ModeDenied(_) => "refused by the mode",
            Check::Refuse(_, Report::Denied) => "denied by a rule",
            other => panic!("{other:?}"),
        }
    }

    /// What `mode` does with a Write in the Workspace that no rule covers.
    fn expected(entrypoint: Entrypoint, mode: Mode) -> &'static str {
        match mode {
            Mode::AcceptEdits | Mode::BypassPermissions => "runs",
            Mode::Default => "asks",
            // The shell asks about a change while it plans (ADR 0041).
            Mode::Plan if entrypoint == Entrypoint::Shell => "asks",
            Mode::Plan | Mode::DontAsk => "refused by the mode",
        }
    }

    /// A sub-agent's calls are judged in the mode its definition names, or in the Session's where
    /// that holds, and at each call anew: a mode the person changes to meanwhile counts as if the
    /// sub-agent had been started in it.
    #[test]
    fn a_sub_agents_calls_are_judged_in_the_mode_its_definition_names() {
        let kinds = MODES.iter().map(|mode| mode.name()).chain(["auto"]);
        let kinds: Vec<&str> = kinds.collect();
        for entrypoint in CLIENTS {
            for at_launch in MODES {
                for kind in &kinds {
                    let (mut memory, mut other) = (Memory::default(), Memory::default());
                    let mut actions = session(entrypoint, at_launch, &mut memory);
                    let child = launched(&mut actions, kind);
                    let mut worker = working(&mut actions, &child, &mut other);
                    for now in [
                        at_launch,
                        Mode::BypassPermissions,
                        Mode::Default,
                        Mode::Plan,
                    ] {
                        match entrypoint {
                            Entrypoint::Shell => actions.set_shell_mode(now),
                            _ => actions.set_mode(now),
                        }
                        let named = DeclaredMode::parse(kind).unwrap();
                        let mode = named.within(now);
                        let what = format!("{entrypoint:?}: {kind} in {now:?}");
                        assert_eq!(worker.mode(), mode, "{what}");
                        let outcome = outcome(&mut worker, "a.txt");
                        // One that plans in a Session that plans asks nobody when its
                        // definition names dontAsk.
                        let silent = (now, *kind) == (Mode::Plan, "dontAsk");
                        match silent {
                            true => assert_eq!(outcome, "refused by the mode", "{what}"),
                            false => assert_eq!(outcome, expected(entrypoint, mode), "{what}"),
                        }
                        let bypass = worker.judged().policy.bypass_available;
                        assert_eq!(bypass, mode != Mode::Plan, "{what}");
                        assert_eq!(actions.mode(), now, "the Session's own mode stays");
                    }
                }
            }
        }
    }

    /// One that plans with its Session though its definition names dontAsk asks nobody, nor does
    /// one it starts, and what refuses their calls names neither mode
    /// (fixtures/background/agent-modes-print.json, plan with dontAsk). Once the Session does not
    /// plan any more, it is dontAsk that refuses them.
    #[test]
    fn a_refusal_names_no_mode_where_one_that_plans_asks_nobody() {
        for entrypoint in CLIENTS {
            let mut memories = [(); 3].map(|()| Memory::default());
            let [memory, middle, last] = &mut memories;
            let mut actions = session(entrypoint, Mode::Plan, memory);
            let child = launched(&mut actions, "dontAsk");
            let mut worker = working(&mut actions, &child, middle);
            let nested = launched(&mut worker, "plain");
            let mut nested = working(&mut worker, &nested, last);
            for (now, reason) in [
                (Mode::Plan, "."),
                (
                    Mode::Default,
                    " because Ryuzi is running in don't ask mode.",
                ),
            ] {
                match entrypoint {
                    Entrypoint::Shell => actions.set_shell_mode(now),
                    _ => actions.set_mode(now),
                }
                let shell = call("b", "Bash", r#"{"command":"mkdir made"}"#);
                for call in [write("a.txt"), shell] {
                    let tool = &call.name;
                    let expected = format!("Permission to use {tool} has been denied{reason} ");
                    for judged in [&mut worker, &mut nested] {
                        let Check::ModeDenied(refused) = judged.check(&call) else {
                            panic!("{entrypoint:?}: {tool} in {now:?} is not refused");
                        };
                        let text = refused.content;
                        assert!(text.starts_with(&expected), "{entrypoint:?}: {text}");
                    }
                }
            }
        }
    }

    /// AC2: no mode of the Session or of a definition lets a call run that a deny rule names, one
    /// given while the sub-agent runs included.
    #[test]
    fn a_deny_rule_of_the_session_holds_in_every_mode_a_definition_names() {
        for entrypoint in CLIENTS {
            for mode in MODES {
                for named in MODES {
                    let (mut memory, mut other) = (Memory::default(), Memory::default());
                    let mut actions = session(entrypoint, mode, &mut memory);
                    let deny = |actions: &Actions<&mut Memory>, rule: &str| {
                        let rule = Rule::parse(rule).unwrap();
                        actions
                            .judged()
                            .policy
                            .add(Kind::Deny, rule, Source::Project);
                    };
                    deny(&actions, "Edit(before.txt)");
                    let child = launched(&mut actions, named.name());
                    let mut worker = working(&mut actions, &child, &mut other);
                    deny(&actions, "Edit(during.txt)");
                    for file in ["before.txt", "during.txt"] {
                        assert_eq!(
                            outcome(&mut worker, file),
                            "denied by a rule",
                            "{entrypoint:?}: {named:?} in {mode:?}, {file}"
                        );
                    }
                }
            }
        }
    }

    /// The mode of a sub-agent that another one starts builds on that one's, not on the
    /// Session's (fixtures/background/agent-modes-print.json, nested; the other pairs are read from
    /// source, chunk-4zpg8dzx.js, `es` on the caller's context).
    #[test]
    fn a_nested_sub_agents_mode_builds_on_that_of_the_one_that_starts_it() {
        for entrypoint in CLIENTS {
            for (outer, inner, mode) in [
                ("acceptEdits", "plain", Mode::AcceptEdits),
                ("acceptEdits", "plan", Mode::AcceptEdits),
                ("plan", "acceptEdits", Mode::Plan),
                ("dontAsk", "acceptEdits", Mode::AcceptEdits),
                ("dontAsk", "bypassPermissions", Mode::DontAsk),
                ("plain", "acceptEdits", Mode::AcceptEdits),
            ] {
                let mut memories = [(); 3].map(|()| Memory::default());
                let [memory, middle, last] = &mut memories;
                let mut actions = session(entrypoint, Mode::Default, memory);
                let child = launched(&mut actions, outer);
                let mut worker = working(&mut actions, &child, middle);
                let nested = launched(&mut worker, inner);
                let mut nested = working(&mut worker, &nested, last);
                let what = format!("{entrypoint:?}: {inner} in {outer}");
                assert_eq!(nested.mode(), mode, "{what}");
                assert_eq!(
                    outcome(&mut nested, "a.txt"),
                    expected(entrypoint, mode),
                    "{what}"
                );
                match entrypoint {
                    Entrypoint::Shell => actions.set_shell_mode(Mode::BypassPermissions),
                    _ => actions.set_mode(Mode::BypassPermissions),
                }
                assert_eq!(nested.mode(), Mode::BypassPermissions, "{what}");
            }
        }
    }

    /// Within its call, too, a sub-agent runs in the mode its definition names, and the Session
    /// has its own mode, tools and agent back once it ended.
    #[test]
    fn a_sub_agent_within_its_call_runs_in_its_own_mode_and_leaves_the_sessions() {
        for entrypoint in CLIENTS {
            for (kind, runs) in [("acceptEdits", true), ("dontAsk", false), ("plain", false)] {
                let mut memory = Memory::default();
                let mut actions = session(entrypoint, Mode::Default, &mut memory);
                actions.agents.foreground = true;
                let offered = actions.offered();
                let mut replies = [
                    reply(vec![Content::ToolUse(write("a.txt"))], "tool_use"),
                    reply(vec![Content::Text("Done.".into())], "end_turn"),
                ]
                .into_iter();
                let input = format!(
                    r#"{{"description":"Work","prompt":"Look.","subagent_type":"{kind}","run_in_background":false}}"#
                );
                let (result, _) = run(
                    &mut actions,
                    &call("a", "Agent", &input),
                    Grant::Mode,
                    &mut |request| match request {
                        TurnRequest::Isolated(..) => Ok(replies.next().unwrap()),
                        _ => panic!("the sub-agent's requests alone"),
                    },
                    &Cancel::default(),
                    &mut Vec::new(),
                    &mut |_, _, _| None,
                )
                .unwrap();
                let what = format!("{entrypoint:?}: {kind}");
                assert!(
                    result.content.contains("Done."),
                    "{what}: {}",
                    result.content
                );
                assert_eq!(actions.mode(), Mode::Default, "{what}");
                assert_eq!(actions.judged().active_agent, None, "{what}");
                assert_eq!(actions.offered(), offered, "{what}");
                assert_eq!(outcome(&mut actions, "b.txt"), "asks", "{what}");
                drop(actions);
                let written = memory.files.contains_key(Path::new(r"D:\p\ws\a.txt"));
                assert_eq!(written, runs, "{what}");
            }
        }
    }

    /// The shell's dialog names the sub-agent it is about: once one with a mode of its own has
    /// ended, the one that started it within its call again.
    #[test]
    fn a_dialog_after_a_nested_sub_agent_names_the_one_that_started_it() {
        let mut memory = Memory::default();
        let mut actions = session(Entrypoint::Shell, Mode::Default, &mut memory);
        actions.agents.foreground = true;
        let delegate = |id: &str, kind: &str| {
            let input = serde_json::json!({
                "description": "Work", "prompt": "Look.", "subagent_type": kind
            });
            call(id, "Agent", &input.to_string())
        };
        let done = || reply(vec![Content::Text("Done.".into())], "end_turn");
        let uses = |call: ToolUse| reply(vec![Content::ToolUse(call)], "tool_use");
        let mut replies = [
            uses(delegate("b", "plan")),
            uses(write("inner.txt")),
            done(),
            uses(write("outer.txt")),
            done(),
        ]
        .into_iter();
        let session = actions.judgement();
        let mut asked = Vec::new();
        run_with_questions(
            &mut actions,
            &delegate("a", "plain"),
            Grant::Mode,
            &mut |_| Ok(replies.next().unwrap()),
            &Cancel::default(),
            &mut Vec::new(),
            &mut |_, _, _| None,
            &mut |_, _| {
                asked.push(judged(&session).active_agent.clone());
                Answer::Yes
            },
            &mut |_, _| {},
            &[],
            "",
        )
        .unwrap();
        assert_eq!(asked, [Some("plan".into()), Some("plain".into())]);
        assert_eq!(judged(&session).active_agent, None);
    }

    /// A teammate takes neither the mode nor the skills of its definition in the comparator, and
    /// is refused as before while the mode would change.
    #[test]
    fn a_teammate_is_not_started_in_another_mode() {
        let mut memory = Memory::default();
        let mut actions = session(Entrypoint::Shell, Mode::Default, &mut memory);
        let input = r#"{"description":"Work","prompt":"Look.","name":"mate","subagent_type":"acceptEdits"}"#;
        let refused = prepare(&mut actions, &call("a", "Agent", input), &[], "", true);
        let refused = refused.map(|_| ()).unwrap_err();
        assert!(
            refused.contains("sets permissionMode, which is not supported yet"),
            "{refused}"
        );
        let input = input.replace("acceptEdits", "default");
        assert!(prepare(&mut actions, &call("b", "Agent", &input), &[], "", true).is_ok());
    }

    fn skill(name: &str) -> Command {
        Command {
            name: name.to_owned(),
            description: "Described".into(),
            aliases: Vec::new(),
            hint: None,
            origin: Origin::User,
            fullscreen_only: false,
            file: Some(PromptFile {
                path: format!("{name}/SKILL.md").into(),
                skill: true,
                user_invocable: true,
                model_invocable: true,
                workflow: None,
            }),
        }
    }

    /// The texts that start the conversation of a sub-agent of the type `own:type` that names `skills`,
    /// in a Session with the skills `known`.
    fn started(known: &[&str], skills: &[&str], deny: Option<&str>) -> Vec<String> {
        let mut memory = Memory::default();
        let known = known.iter().map(|name| skill(name)).collect();
        let actions = Actions::new(Policy::default(), Places::default(), &mut memory).with_skills(
            Catalog::new(known, Vec::new(), false),
            |skill, args| {
                assert_eq!(args, "");
                if skill.name == "gone" {
                    return Err(SkillError::Unknown);
                }
                Ok(SkillPrompt {
                    body: format!("{} body", skill.name),
                    declares_tools: true,
                })
            },
            |_, _| Vec::new(),
        );
        if let Some(rule) = deny {
            let rule = Rule::parse(rule).unwrap();
            let mut judged = actions.judged();
            judged.policy.add(Kind::Deny, rule, Source::Project);
        }
        let mut agent = agent("own:type", "Described");
        agent.definition.skills = skills.iter().map(|name| (*name).to_owned()).collect();
        let messages = opening(&actions, &agent, "Look.");
        match messages.as_slice() {
            [] => Vec::new(),
            [Message::User(prompt), Message::UserBlocks(blocks)] => {
                let blocks = blocks.iter().map(|block| match block {
                    Content::Text(text) => text.clone(),
                    other => panic!("{other:?}"),
                });
                [prompt.clone()].into_iter().chain(blocks).collect()
            }
            other => panic!("{other:?}"),
        }
    }

    /// Each skill's tags name it as the definition does, whichever plugin it is found in, and its
    /// body follows them; a name that `known` does not have, that a rule denies, or whose file is
    /// gone, leaves nothing.
    #[test]
    fn a_skill_is_named_as_the_definition_names_it() {
        let known = ["review", "own:check", "other:check", "gone"];
        let tags = "<command-message>check</command-message>\n<command-name>check</command-name>\n\
                    <skill-format>true</skill-format>";
        assert_eq!(
            started(&known, &["check"], None),
            ["Look.\n", tags, "own:check body"]
        );
        assert_eq!(
            started(&known, &["a<b", "gone", "check", "check"], None),
            ["Look.\n", tags, "own:check body"]
        );
        for deny in ["Skill", "Skill(own:check)"] {
            let left = started(&known, &["check"], Some(deny));
            assert_eq!(left, [""; 0], "{deny}");
        }
        for name in ["nosuch", "gone"] {
            assert_eq!(started(&known, &[name], None), [""; 0], "{name}");
        }
        assert_eq!(started(&known, &[], None), [""; 0]);
        assert!(super::tags("a<b").starts_with("<command-message>a&lt;b</command-message>\n"));
    }

    /// Only the first 32 different names count (chunk-4zpg8dzx.js, read from source).
    #[test]
    fn a_definition_gives_at_most_32_skills() {
        let known: Vec<String> = (0..40).map(|n| format!("skill-{n:02}")).collect();
        let known: Vec<&str> = known.iter().map(String::as_str).collect();
        let named: Vec<&str> = ["nosuch", "nosuch"]
            .into_iter()
            .chain(known.clone())
            .collect();
        let texts = started(&known, &named, None);
        assert_eq!(texts.len(), 1 + 2 * 31);
        assert_eq!(texts.last().unwrap(), "skill-30 body");
    }
}
