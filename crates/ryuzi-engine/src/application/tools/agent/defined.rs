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
/// no sub-agent: it has a hook.
pub(super) fn mode(agent: &Agent) -> Result<Option<DeclaredMode>, String> {
    match agent.definition.hooks {
        true => Err(not_applied(agent, "hooks")),
        false => Ok(agent.definition.permission_mode),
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

impl<E: Effects> Actions<E> {
    /// What this conversation hands on to a sub-agent that a message of it resumes: the modes that
    /// one goes through from the Session's before its own. All of its own where it `started` that
    /// one, and else the mode it runs in, unless that allows more than the Session's
    /// (agent-modes-print.json, resumers; chunk-r8434nwf.js, `UBr`).
    pub(in super::super) fn modes_handed_on(&self, started: bool) -> Vec<DeclaredMode> {
        let modes = self.judged().declared_modes.clone();
        if started {
            return modes;
        }
        let modes = modes.iter();
        match modes.fold(Mode::Default, |mode, named| named.within(mode)) {
            mode @ (Mode::Plan | Mode::DontAsk) => vec![DeclaredMode::Mode(mode)],
            // One that accepts edits allows more than a Session its mode counts in, and a Session
            // in dontAsk holds over one in default.
            _ => Vec::new(),
        }
    }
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

    /// Puts this sub-agent, which a message resumes, in the mode `own` its definition names, after
    /// the `modes` of the one that resumes it ([`Actions::modes_handed_on`]), under the policy the
    /// `session` has now.
    pub(super) fn resume_in(
        &mut self,
        session: &Judgement,
        modes: Vec<DeclaredMode>,
        own: Option<DeclaredMode>,
    ) {
        self.policy.clone_from(&session.policy);
        self.plan.clone_from(&session.plan);
        self.declared_modes = modes;
        self.declared_modes.extend(own);
        self.enter_declared_modes();
    }

    /// Puts this sub-agent back in its own mode, from the one the Session is in now: the modes
    /// the definitions name take turns, from the outermost sub-agent to this one.
    pub(in crate::application::tools) fn enter_declared_modes(&mut self) {
        self.asks_nobody = false;
        let modes = std::mem::take(&mut self.declared_modes);
        modes.iter().for_each(|declared| self.enter(*declared));
        self.declared_modes = modes;
        if let Some(held) = self.held_to {
            let current = self.shell_mode();
            match held.widens(current) {
                true => {
                    let silent = held == Mode::DontAsk || self.silent_observer;
                    self.asks_nobody |= silent && current == Mode::Plan;
                }
                false => self.change_to(held),
            }
        }
    }

    /// Holds this observer to the mode it is in now, from here on: where the Session's allows
    /// more, it stays in this one (chunk-4zpg8dzx.js, `es`; chunk-4z78tg5j.js, `W_`; read from
    /// source).
    pub(super) fn hold_mode(&mut self) {
        self.held_to = Some(self.shell_mode());
    }

    /// The rules stay the Session's own in every mode (chunk-4zpg8dzx.js, `es`; chunk-apeq4vjx.js,
    /// `lao`, which changes the mode alone).
    fn enter(&mut self, declared: DeclaredMode) {
        let current = self.shell_mode();
        let mode = declared.within(current);
        // One in plan mode whose definition names dontAsk plans on, and asks nobody.
        let silent = declared == DeclaredMode::Mode(Mode::DontAsk);
        self.asks_nobody |= silent && mode == Mode::Plan;
        self.change_to(mode);
    }

    fn change_to(&mut self, mode: Mode) {
        if mode == Mode::Plan {
            // Another Session it writes to does not take it for one that could bypass
            // ([`crate::domain::cross_session::Class`]).
            self.policy.bypass_available = false;
        }
        if mode == self.shell_mode() {
            return;
        }
        if mode == Mode::Plan && self.entrypoint == Entrypoint::Shell {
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
    use super::super::super::workflow::agents::{Narrowing, Requested};
    use super::super::super::{run_turn, Check, ClientCapabilities, Grant, Report};
    use super::super::{prepare, run, run_with_questions, Owner};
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
        agent.definition.permission_mode = DeclaredMode::parse(mode);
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
        let input = serde_json::json!({"file_path": Path::new(fixture_path!("ws")).join(file), "content": "x"});
        call("w", "Write", &input.to_string())
    }

    /// What becomes of a Write in the Workspace.
    fn outcome(actions: &mut Actions<&mut Memory>, file: &str) -> &'static str {
        outcome_of(actions, &write(file))
    }

    fn outcome_of(actions: &mut Actions<&mut Memory>, call: &ToolUse) -> &'static str {
        match actions.check(call) {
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

    /// A workflow's agent of a type is judged as a sub-agent of that type is, at each of its
    /// attempts: in every mode of the Session, in one the person changes to while it runs, and
    /// under the Session's rules, an allow rule in plan mode among them (chunk-dy1shxyf.js, which
    /// starts it with the runner of a sub-agent and names no mode; read from source).
    #[test]
    fn a_workflows_agent_is_judged_as_a_sub_agent_of_its_type_is() {
        let kinds = MODES.iter().map(|mode| mode.name());
        let kinds: Vec<&str> = kinds.chain(["auto", "plain"]).collect();
        let calls = [
            write("allowed.txt"),
            write("other.txt"),
            call("b", "Bash", r#"{"command":"mkdir made"}"#),
            call("b", "Bash", r#"{"command":"mkdir allowed"}"#),
        ];
        for entrypoint in CLIENTS {
            for (at_launch, kind) in MODES
                .iter()
                .flat_map(|at| kinds.iter().map(|it| (*at, *it)))
            {
                let mut memories = [(); 4].map(|()| Memory::default());
                let [memory, other, first, second] = &mut memories;
                let mut actions = session(entrypoint, at_launch, memory);
                for rule in ["Edit(allowed.txt)", "Bash(mkdir allowed)"] {
                    let rule = Rule::parse(rule).unwrap();
                    let policy = &mut actions.judged().policy;
                    policy.add(Kind::Allow, rule, Source::Project);
                }
                let child = launched(&mut actions, kind);
                let template = actions.workflow_template("toolu_wf");
                let narrowing = Narrowing {
                    agent_type: Some(kind.to_owned()),
                    ..Narrowing::default()
                };
                let asked = Requested {
                    narrowing: std::sync::Arc::new(narrowing),
                    ..Requested::default()
                };
                let mut sub_agent = working(&mut actions, &child, other);
                let mut attempts = [first, second].map(|memory| {
                    let made = template.worker(memory, "Look.".into(), "label", &asked, None);
                    let Ok((attempt, _)) = made else {
                        panic!("no agent of the type {kind}");
                    };
                    attempt.judged().agents = Scope::Child(vec!["Write", "Bash"]);
                    attempt
                });
                for now in [at_launch].into_iter().chain(MODES) {
                    match entrypoint {
                        Entrypoint::Shell => actions.set_shell_mode(now),
                        _ => actions.set_mode(now),
                    }
                    for attempt in &mut attempts {
                        let what = format!("{entrypoint:?}: {kind} from {at_launch:?} in {now:?}");
                        assert_eq!(attempt.mode(), sub_agent.mode(), "{what}");
                        for call in &calls {
                            let expected = outcome_of(&mut sub_agent, call);
                            assert_eq!(outcome_of(attempt, call), expected, "{what}: {call:?}");
                        }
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

    /// What `act` gives while the Turn of the sub-agent `from`, or of the main conversation, runs
    /// on `actions`.
    fn during<'a, R>(
        actions: &mut Actions<&'a mut Memory>,
        from: Option<&str>,
        act: impl FnOnce(&mut Actions<&'a mut Memory>) -> R,
    ) -> R {
        let owner = from.map(|id| Owner {
            id: id.to_owned(),
            foreground: false,
            depth: 1,
        });
        let outer = std::mem::replace(&mut actions.agent_owner, owner);
        let acted = act(actions);
        actions.agent_owner = outer;
        acted
    }

    /// The Agent call for a sub-agent `name` of the type `kind`.
    fn named(name: &str, kind: &str, background: bool) -> ToolUse {
        let input = serde_json::json!({"name": name, "description": "Work", "prompt": "Look.",
            "subagent_type": kind, "run_in_background": background});
        call(name, "Agent", &input.to_string())
    }

    fn to_beta() -> ToolUse {
        let input = r#"{"to":"beta","message":"Write it."}"#;
        call("s", "SendMessage", input)
    }

    /// The sub-agent `name` of the type `kind`, which `from` starts in the background: its ID, its
    /// own Actions on `memory` and what stops it.
    fn begun<'a>(
        actions: &mut Actions<&'a mut Memory>,
        from: Option<&str>,
        (name, kind): (&str, &str),
        memory: &'a mut Memory,
    ) -> (String, Actions<&'a mut Memory>, Cancel) {
        during(actions, from, |actions| {
            run(
                actions,
                &named(name, kind, true),
                Grant::Mode,
                &mut |_| panic!("the launch only queues work"),
                &Cancel::default(),
                &mut Vec::new(),
                &mut |_, _, _| None,
            )
            .unwrap();
        });
        let (worker, cancel) = actions.next_agent(|| memory).unwrap();
        let (id, _) = worker.agents.mail.clone().unwrap();
        (id, worker, cancel)
    }

    /// The mode of a sub-agent that a message resumes builds on that of who sent it, not of the
    /// sub-agent that started it: on the Session's where the main conversation did, also after a
    /// message that waited for its run to end, on that of the one that started it, and on that of
    /// any other sub-agent where it allows no more than the Session's
    /// (fixtures/background/agent-modes-print.json, resumers). A mode the person changes to since
    /// counts as in any other sub-agent.
    #[test]
    fn a_resumed_sub_agents_mode_builds_on_that_of_who_resumes_it() {
        #[derive(Debug, Clone, Copy, PartialEq)]
        enum By {
            Main,
            Starter,
            Sibling,
        }
        use By::{Main, Sibling, Starter};
        use Mode::{AcceptEdits, Default as Ask, DontAsk, Plan};
        for entrypoint in CLIENTS {
            // Who sends beta the message, and whether it waits; the mode of the Session, those
            // that the types of alpha and of beta name, and the one beta goes on in. Alpha is the
            // sub-agent that sends it or that started beta.
            for (by, waits, now, other, own, mode) in [
                (Main, false, Ask, "acceptEdits", "plain", Ask),
                (Main, false, Ask, "dontAsk", "plain", Ask),
                (Main, false, Ask, "plan", "acceptEdits", AcceptEdits),
                (Main, true, Ask, "acceptEdits", "plain", Ask),
                (Starter, false, Ask, "acceptEdits", "plain", AcceptEdits),
                (Starter, false, Ask, "plan", "acceptEdits", Plan),
                (Sibling, false, Ask, "plain", "plain", Ask),
                (Sibling, false, Ask, "acceptEdits", "plain", Ask),
                (Sibling, false, Ask, "dontAsk", "plain", DontAsk),
                (Sibling, false, Ask, "plan", "plain", Plan),
                (Sibling, false, Ask, "plan", "acceptEdits", Plan),
                (Sibling, false, Ask, "dontAsk", "acceptEdits", AcceptEdits),
                (Sibling, false, Ask, "plain", "acceptEdits", AcceptEdits),
                (Sibling, false, DontAsk, "default", "plain", DontAsk),
                (Sibling, false, DontAsk, "acceptEdits", "plain", DontAsk),
                (Sibling, false, DontAsk, "plan", "acceptEdits", Plan),
                (Sibling, true, Ask, "acceptEdits", "plain", Ask),
                (Sibling, true, Ask, "plan", "acceptEdits", AcceptEdits),
                (Sibling, true, Ask, "dontAsk", "plain", Ask),
            ] {
                let what = format!("{entrypoint:?}, {now:?}: {by:?}, {waits}, {other}, {own}");
                let mut memories = [(); 4].map(|()| Memory::default());
                let [memory, first, second, third] = &mut memories;
                let mut main = session(entrypoint, now, memory);
                let (alpha, mut one, _cancel) = begun(&mut main, None, ("alpha", other), first);
                // Alpha's own run, which goes on for as long as beta does.
                let _run = one.agents.queued.pop_front();
                let nested = by != Sibling;
                let (starter, from) = match nested {
                    true => (&mut one, Some(alpha.as_str())),
                    false => (&mut main, None),
                };
                let (beta, mut two, cancel) = begun(starter, from, ("beta", own), second);
                let send = |main: &mut Actions<_>, one: &mut Actions<_>| {
                    let (sender, from) = match by {
                        Main => (main, None),
                        Starter | Sibling => (one, Some(alpha.as_str())),
                    };
                    let (sent, ..) = during(sender, from, |sender| {
                        sender.run_messaging(&to_beta(), Grant::Mode)
                    });
                    let answer = sent.content;
                    assert!(answer.contains(r#""success":true"#), "{what}: {answer}");
                };
                let told = two.run_agent(
                    &cancel,
                    &mut |_, _, _| {
                        if waits {
                            send(&mut main, &mut one);
                        }
                        Ok(reply(vec![Content::Text("Report.".into())], "end_turn"))
                    },
                    &mut |_, _| Ok(()),
                    &mut |_, _| Answer::No,
                    &mut |_, _, _| None,
                );
                let starter = if nested { &mut one } else { &mut main };
                starter.finish_agent(&beta, told);
                if !waits {
                    send(&mut main, &mut one);
                }
                let holder = match (waits, by) {
                    (true, _) if nested => &mut one,
                    (true, _) | (false, Main) => &mut main,
                    (false, _) => &mut one,
                };
                let (mut worker, _) = holder.next_agent(|| third).expect(&what);
                worker.judged().agents = Scope::Child(vec!["Write", "Bash"]);
                assert_eq!(worker.mode(), mode, "{what}");
                let outcome = outcome(&mut worker, "a.txt");
                assert_eq!(outcome, expected(entrypoint, mode), "{what}");
                match entrypoint {
                    Entrypoint::Shell => main.set_shell_mode(Mode::BypassPermissions),
                    _ => main.set_mode(Mode::BypassPermissions),
                }
                assert_eq!(worker.mode(), Mode::BypassPermissions, "{what}");
            }
        }
    }

    /// With background tasks off the run a message starts is within the send, in the same mode
    /// (fixtures/background/agent-modes-print.json, resumers, no background).
    #[test]
    fn a_sub_agent_resumed_within_a_send_is_in_the_mode_of_who_resumes_it() {
        let uses = |call: ToolUse| reply(vec![Content::ToolUse(call)], "tool_use");
        let done = || reply(vec![Content::Text("Done.".into())], "end_turn");
        let load = || call("t", "ToolSearch", r#"{"query":"select:SendMessage"}"#);
        for entrypoint in CLIENTS {
            // Whether alpha started beta and the main conversation resumes it, or alpha does.
            for (nested, other, own, mode) in [
                (true, "acceptEdits", "plain", Mode::Default),
                (true, "plan", "acceptEdits", Mode::AcceptEdits),
                (false, "acceptEdits", "plain", Mode::Default),
                (false, "plan", "acceptEdits", Mode::Plan),
                (false, "dontAsk", "plain", Mode::DontAsk),
                (false, "plain", "acceptEdits", Mode::AcceptEdits),
            ] {
                let what = format!("{entrypoint:?}: {nested}, {other}, {own}");
                let mut memory = Memory::default();
                let mut actions = session(entrypoint, Mode::Default, &mut memory);
                actions.agents.foreground = true;
                let (alpha, beta) = (named("alpha", other, false), named("beta", own, false));
                let (launches, ends) = match nested {
                    true => (vec![uses(alpha), uses(beta), done(), done()], 1),
                    false => (vec![uses(beta), done(), uses(alpha)], 2),
                };
                let resumed = [uses(load()), uses(to_beta()), uses(write("a.txt")), done()];
                let ends = (0..ends).map(|_| done());
                let mut replies = launches.into_iter().chain(resumed).chain(ends);
                let mut asked = 0;
                run_turn(
                    &mut actions,
                    &[],
                    &mut |_| Ok(replies.next().expect(&what)),
                    &mut |_, _| {
                        asked += 1;
                        Answer::Yes
                    },
                    &mut |_| {},
                    &Cancel::default(),
                    &mut |_, _| Ok(()),
                )
                .unwrap();
                assert_eq!(replies.count(), 0, "{what}");
                assert_eq!(actions.mode(), Mode::Default, "{what}");
                drop(actions);
                let written = memory
                    .files
                    .contains_key(Path::new(fixture_path!("ws", "a.txt")));
                let outcome = match (written, asked) {
                    (true, 0) => "runs",
                    (true, _) => "asks",
                    (false, _) => "refused by the mode",
                };
                assert_eq!(outcome, expected(entrypoint, mode), "{what}");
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
                let written = memory
                    .files
                    .contains_key(Path::new(fixture_path!("ws", "a.txt")));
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

    /// A teammate starts whatever mode its type names and runs in the Session's: neither freer nor
    /// more bound than one of a type that names none, also once the person changes the mode. It
    /// gets no skill of its type either (chunk-azkw7jhh.js, `dt`, read from source).
    #[test]
    fn a_teammate_runs_in_the_sessions_mode_whatever_its_type_names() {
        let kinds = MODES.iter().map(|mode| mode.name()).chain(["auto"]);
        let kinds: Vec<&str> = kinds.collect();
        for at_launch in MODES {
            for kind in &kinds {
                let (mut memory, mut other) = (Memory::default(), Memory::default());
                let mut actions = session(Entrypoint::Shell, at_launch, &mut memory);
                let input = format!(
                    r#"{{"description":"Work","prompt":"Look.","name":"mate","subagent_type":"{kind}"}}"#
                );
                let child = prepare(&mut actions, &call("a", "Agent", &input), &[], "", true);
                let child = child.unwrap();
                assert!(child.opening.is_empty());
                let mut worker = working(&mut actions, &child, &mut other);
                for now in [at_launch, Mode::Default, Mode::AcceptEdits, Mode::Plan] {
                    actions.set_shell_mode(now);
                    let what = format!("{kind} in {now:?}, started in {at_launch:?}");
                    assert_eq!(worker.mode(), now, "{what}");
                    let expected = expected(Entrypoint::Shell, now);
                    assert_eq!(outcome(&mut worker, "a.txt"), expected, "{what}");
                }
            }
        }
    }

    /// A type with a hook starts no teammate either, as long as Ryuzi runs no hook of a definition
    /// (ruling 05).
    #[test]
    fn a_type_with_a_hook_starts_no_teammate() {
        let mut memory = Memory::default();
        let mut actions = session(Entrypoint::Shell, Mode::Default, &mut memory);
        let mut hooked = naming("plan");
        hooked.definition.hooks = true;
        actions.enable_agents(&Default::default(), vec![hooked], None);
        let input =
            r#"{"description":"Work","prompt":"Look.","name":"mate","subagent_type":"plan"}"#;
        let refused = prepare(&mut actions, &call("a", "Agent", input), &[], "", true);
        let refused = refused.map(|_| ()).unwrap_err();
        assert!(
            refused.contains("sets hooks, which is not supported yet"),
            "{refused}"
        );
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
