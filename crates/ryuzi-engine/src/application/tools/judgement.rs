//! Session judgement, tool inventory, and the state retained from file reads.

use super::*;
use crate::domain::agent::Agent;
use crate::domain::isolation;
use crate::domain::orchestration::Switches;
use crate::domain::proactivity;
use crate::domain::worktree;
use std::hash::{DefaultHasher, Hash, Hasher};

/// The text of the system message that announces working directories added to the Session, as
/// the comparator's next request carries it after the tool_result
/// (fixtures/authorization/bash-repeat-approval-120x40.json, the path case).
pub fn directories_added(dirs: &[PathBuf]) -> String {
    let mut text = DIRECTORIES_ADDED.to_owned();
    for dir in dirs {
        text.push_str(&format!("\n  - {}", dir.display()));
    }
    text
}

const DIRECTORIES_ADDED: &str = "# Environment update\n - Additional working directories added:";

/// Whether `message` is a [`directories_added`].
pub(in crate::application) fn tells_of_directories(message: &Message) -> bool {
    matches!(message, Message::System(text) if text.starts_with(DIRECTORIES_ADDED))
}

/// The folder a `/add-dir` path names, and what stops it being added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Folder {
    Missing(PathBuf),
    /// A file, not a folder.
    File(PathBuf),
    /// A working directory already: the project root (`root`) or one added to it.
    Working {
        path: PathBuf,
        root: bool,
    },
    /// A folder inside the working directory `working`: the project root (`root`) or one added
    /// to it.
    Within {
        path: PathBuf,
        working: PathBuf,
        root: bool,
    },
    /// A folder that can be added.
    New(PathBuf),
}

/// What a Session's calls are judged against: its policy and the places its paths resolve in.
/// The shell shows and changes it while a Turn runs (the /permissions panel and /add-dir), so the
/// Actions share it behind its own lock, which they hold only while they judge a call or resolve
/// a path, never while a Turn waits for a reply, an answer or an effect.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Judgement {
    pub(super) agents: agent::Scope,
    /// The agent whose tools the shell is currently judging.
    pub active_agent: Option<String>,
    /// The list of agent types a request carries while it offers the Agent tool.
    pub(super) agent_list: String,
    /// The agents of the agent files and the built-in types the list is made of.
    pub(super) agent_files: Arc<Vec<Agent>>,
    pub(super) built_ins: Vec<agent::BuiltIn>,
    /// The Agent tool offered in the place of [`agent::SPEC`], as the switches of the agent types
    /// give it.
    pub(super) agent_spec: Option<ToolSpec>,
    /// Workflow with the guidance the sub-agent variables give its agent() options.
    pub(super) workflow_spec: Option<ToolSpec>,
    /// With RYUZI_DISABLE_BACKGROUND_TASKS: Bash is offered without run_in_background, and a Bash
    /// call that names it is refused (fixtures/background/bg-switch-disable-print.json, disable;
    /// agent-switches-120x40.json, offer-disable and disable-bash-bg).
    pub(super) no_background: bool,
    /// The tools the agent file of this sub-agent declares, in declared order: it has no other
    /// (fixtures/background/subagent-custom-print.json, request 2).
    pub(super) agent_tools: Option<Vec<&'static str>>,
    pub(super) agent_exclusions: Vec<&'static str>,
    /// What its type's `disallowedTools` says of tool servers. It holds for a tool a list change
    /// adds later too.
    pub(super) server_exclusions: Vec<Rule>,
    /// The Bash rules a workflow agent's call clamps its commands to (F12 R66): a command they
    /// do not admit is denied before the Session's rules judge it.
    pub(super) clamp: Option<permission::Clamp>,
    /// The permission modes the definitions of this sub-agent and of those that started it name,
    /// from the outermost one, which it runs in where the Session's mode lets it.
    pub(super) declared_modes: Vec<permission::DeclaredMode>,
    /// The mode an observer goes beyond nowhere, however much the Session's allows
    /// ([`Judgement::hold_mode`]).
    pub(super) held_to: Option<Mode>,
    /// Whether this observer's type names dontAsk: no mode of its own, but nobody is asked for it
    /// while the Session plans and what it is held to allows more.
    pub(super) silent_observer: bool,
    /// Whether nobody is asked about this sub-agent's calls, though its mode asks: it plans with
    /// the Session, and one of those definitions, or what it is held to, names dontAsk.
    pub(super) asks_nobody: bool,
    /// Whether this sub-agent runs within its Agent call, or is a workflow's agent: it is offered
    /// ListAgents, which a background one is not (subagent-run-print.json, run-2 against run-1;
    /// workflow-agents-print.json, one).
    pub(super) foreground_child: bool,
    /// The teammate whose calls these are, its own sub-agents' included ([`super::team`]).
    pub(super) teammate: Option<String>,
    /// Whether agent teams are on: the Agent tool then takes a name and its ignored members
    /// (fixtures/background/team-in-process-print.json, on).
    pub(super) teams: bool,
    /// The team block of a teammate launched alone ([`super::team::Alone`]): the main
    /// conversation's system message ends with it, and no conversation of the process can start
    /// a teammate.
    pub(super) team_block: Option<String>,
    /// Whether this is an observer's judgement, which is offered ObserverReport.
    pub(super) observer: bool,
    task_tools: tasks::TaskTools,
    /// The Model at launch, for model-less inventory paths; requests use their own Model.
    launch_model: Option<String>,
    pub(super) task_list: tasks::List,
    pub(super) mcp_tools: Vec<mcp::Definition>,
    /// The server tools a list change added: ToolSearch finds them, while the deferred-tool list
    /// of every request and the tools offered without tool search stay as at start-up
    /// (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json cases[1]).
    pub(super) mcp_added: std::collections::BTreeSet<&'static str>,
    /// The added server tools not announced yet, as when their Turn's Model had no tool search:
    /// none is callable until a Turn on a Model with tool search announces it.
    pub(super) mcp_unannounced: std::collections::BTreeSet<&'static str>,
    /// HTTP declarations still starting and the names advertised in the initial context.
    pub(crate) mcp_pending: Vec<String>,
    pub(crate) mcp_connecting: Vec<String>,
    pub(crate) mcp_instructions: String,
    /// What the tool servers say of their tools, until this sub-agent is told
    /// ([`Judgement::take_guidance`]).
    pub(super) untold_guidance: Vec<String>,
    pub(super) skills: Option<(Arc<Catalog>, String)>,
    pub mode_revision: u64,
    /// Whether the mode was ever changed to another one since the launch.
    mode_changed: bool,
    /// The answers the Session's client declared it can give.
    pub(super) capabilities: ClientCapabilities,
    /// Who opened the Session: every decision that is not about an answer follows it.
    pub(super) entrypoint: Entrypoint,
    pub policy: Policy,
    pub places: Places,
    /// How many additional working directories still precede the primary directory's grant.
    root_granted: Option<usize>,
    pub(super) web_search: web_search::Service,
    /// What AskUserQuestion's option previews hold.
    pub(super) question_format: question::Format,
    pub(super) plan: plan::Plan,
    pub(crate) discovery: tool_search::Discovery,
    /// Whether the shell the Bash tool runs is missing: a tool that needs it is then offered
    /// nowhere, ToolSearch's list of deferred tools included.
    shell_missing: bool,
    /// Whether a command's result shows what it changed in the files of its repository; unset,
    /// only in bypassPermissions ([`Judgement::diffs_commands`]).
    command_diffs: Option<bool>,
    /// Whether the effects can run workflow scripts.
    workflows: bool,
    /// The workflow settings and variables in force.
    orchestration: Switches,
    /// The StructuredOutput tool a print run's `--json-schema` adds to the main conversation,
    /// or a workflow agent's own, for the schema of its call.
    pub(super) structured: Option<structured_output::Structured>,
    /// Coordinator mode, which narrows the tools of the main conversation alone.
    pub(super) coordinator: Option<coordinator::Coordinator>,
    /// The Cron tools' jobs, which every clone of this judgement shares.
    pub(super) cron: cron::Store,
    /// With RYUZI_DISABLE_CRON set to a true value: no Cron tool is offered or found
    /// (fixtures/background/cron-print.json, disabled).
    pub(super) no_cron: bool,
    /// In safe mode, which the launch puts in RYUZI_SAFE_MODE: the Workspace's file of scheduled
    /// jobs is neither read nor written.
    pub(super) safe_mode: bool,
    /// With RYUZI_LOOP_KEEPALIVE set to a true value: the shell gives a dynamic /loop whose tick
    /// schedules nothing one fallback wake-up.
    pub keep_loops: bool,
    /// With RYUZI_LOOP_PERSISTENT set to a true value: /loop's autonomous check keeps the loop
    /// alive when there is nothing to do.
    pub persistent_loops: bool,
    /// The level of `--proactivity`, told to every conversation of the Session.
    pub(super) proactivity: Option<proactivity::Level>,
    /// The worktree EnterWorktree put the Session in, or the launch with `-w`, until ExitWorktree
    /// takes it out. The shell asks about it when it ends (F12 R58).
    pub worktree: Option<crate::domain::worktree::Session>,
    /// The last worktree that was the Session's own in this process, which the command that
    /// resumes it names (fixtures/background/worktree-resume-120x40.json).
    pub own_worktree: Option<PathBuf>,
    /// The environment update a resumed Session's next prompt carries.
    pub(crate) moved: Option<String>,
    /// In a background Session's own process, what holds its writes (F12 R54). Sub-agents share
    /// it.
    pub(super) background: Option<crate::domain::isolation::Isolation>,
}

/// A Session's [`Judgement`], shared by its Actions and the shell.
pub type SharedJudgement = Arc<Mutex<Judgement>>;

/// The judgement behind `shared`, locked. Each change to it is a single call, so a thread that
/// panicked while it held the lock left it whole.
pub fn judged(shared: &SharedJudgement) -> MutexGuard<'_, Judgement> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Judgement {
    /// The answers the Session's client declared it can give.
    #[cfg(test)]
    pub(super) fn capabilities(&self) -> ClientCapabilities {
        self.capabilities
    }

    /// Who opened the Session.
    pub(in crate::application) fn entrypoint(&self) -> Entrypoint {
        self.entrypoint
    }

    pub fn plan_path(&self) -> Option<&Path> {
        self.plan.file()
    }

    /// Whether the files a command changes are compared and shown. Without a setting it is so in
    /// bypassPermissions alone (fixtures/extensions/bash-file-diff-print.json, bypass and off);
    /// the comparator's automatic mode shows them too.
    pub(super) fn diffs_commands(&self) -> bool {
        (self.command_diffs).unwrap_or(self.policy.mode == Mode::BypassPermissions)
    }

    /// Whether a running command can move to the background: not with
    /// RYUZI_DISABLE_BACKGROUND_TASKS (fixtures/background/agent-switches-120x40.json,
    /// disable-bash-key).
    pub fn moves_commands(&self) -> bool {
        !self.no_background
    }

    pub fn shell_mode(&self) -> Mode {
        if self.plan.active {
            Mode::Plan
        } else {
            self.policy.mode
        }
    }

    /// A mode change outside plan approval needs an exit on the next request.
    pub fn cycle_by_key(&mut self, mode: Mode) {
        if self.plan.active {
            self.plan.exit_pending = true;
        }
        self.cycle_to(mode);
    }

    pub fn cycle_to(&mut self, mode: Mode) {
        self.mode_revision += 1;
        self.mode_changed |= mode != self.shell_mode();
        // The launch policy still holds Plan on first entry. Subsequent entries
        // come from the composer, even if the Session initially launched in plan.
        if mode == Mode::Plan && !self.plan.active {
            self.plan.cycled = self.policy.mode != Mode::Plan;
            self.plan.exit_pending = false;
        }
        self.plan.active = mode == Mode::Plan;
        self.policy.mode = if self.plan.active {
            Mode::Default
        } else {
            mode
        };
    }

    /// Does what an answer's offer says: saves its rule as a local one, adds its directory to the
    /// working directories, or switches to acceptEdits. Returns the grant the call then runs
    /// under, and the directory when it was new to the Session's added directories: the primary
    /// working directory the first time it is granted, without adding it twice
    /// (fixtures/authorization/grant-update-request-120x40.json, ADR 0048).
    pub fn accept(&mut self, offer: &Offer) -> (Grant, Option<PathBuf>) {
        match offer {
            Offer::Rule(rule) => {
                self.policy.allow(rule.clone(), Source::Local);
                (Grant::Rule(Source::Local), None)
            }
            Offer::Directory(dir) | Offer::SessionFolder(dir) => {
                let primary = self
                    .places
                    .root()
                    .is_some_and(|root| permission::same_path(root, dir));
                let added = match primary {
                    true => {
                        let new = self.root_granted.is_none();
                        let additional = self.places.additional().len();
                        self.root_granted.get_or_insert(additional);
                        new
                    }
                    false => self.places.add(dir.clone()),
                };
                (Grant::Rule(Source::Session), added.then(|| dir.clone()))
            }
            Offer::AcceptEdits | Offer::AcceptEditsFromPlan => {
                // Unmeasured order. Follow the measured mode-key and resumed-launch exits.
                self.cycle_by_key(Mode::AcceptEdits);
                (Grant::Mode, None)
            }
            Offer::AcceptEditsIn(dir) => {
                self.cycle_by_key(Mode::AcceptEdits);
                (
                    Grant::Mode,
                    self.places.add(dir.clone()).then(|| dir.clone()),
                )
            }
            Offer::ReadFolder(dir) => {
                self.policy
                    .allow(permission::read_folder_rule(dir), Source::Session);
                (Grant::Rule(Source::Session), None)
            }
            Offer::Nothing => (Grant::Rule(Source::Session), None),
        }
    }

    /// Removes an additional directory, keeping the remaining grants in their original order.
    pub(crate) fn remove_directory(&mut self, folder: &Path) -> bool {
        let Some(removed) = self.places.remove(folder) else {
            return false;
        };
        if let Some(at) = self.root_granted.filter(|&at| removed < at) {
            self.root_granted = Some(at - 1);
        }
        true
    }

    /// Whether RYUZI_DISABLE_CRON turned the Cron tools, and /loop with them, off.
    pub fn cron_disabled(&self) -> bool {
        self.no_cron
    }

    pub(super) fn disabled(&self, name: &str) -> bool {
        self.disabled_for(name, "", None)
    }

    pub(crate) fn mcp_server(&self, name: &str) -> Option<McpServer<'static>> {
        if !name.starts_with("mcp__") {
            return None;
        }
        self.mcp_tools
            .iter()
            .find(|tool| tool.spec.name == name)
            .map(|tool| tool.server)
    }

    /// The name of the server that has the tool `name`.
    pub(super) fn server_of(&self, name: &str) -> Option<&'static str> {
        self.mcp_server(name).map(|server| match server {
            McpServer::Unique(owner) | McpServer::Ambiguous(owner) => owner,
        })
    }

    pub(super) fn enabled_mcp<'a>(&'a self, model: &'a str) -> impl Iterator<Item = ToolSpec> + 'a {
        self.mcp_tools
            .iter()
            .filter(move |tool| !self.disabled_for(tool.spec.name, model, Some(tool.server)))
            .map(|tool| tool.spec)
    }

    pub(super) fn withheld_by_agent(&self, name: &str) -> bool {
        (self.agent_tools.as_ref()).is_some_and(|tools| !tools.contains(&name))
            || self.agent_exclusions.contains(&name)
            || self.server_exclusions.iter().any(|rule| {
                let server = self.mcp_server(name);
                server.is_some() && rule.covers(name, server, permission::Kind::Deny)
            })
    }

    /// Whether this conversation is a coordinator's: the main one, in coordinator mode.
    pub(super) fn coordinating(&self) -> bool {
        !matches!(self.agents, agent::Scope::Child(_)) && self.coordinator.is_some()
    }

    /// Whether coordinator mode keeps `name` from this conversation, the main one: a worker's
    /// offer stays what it is without the mode.
    pub(super) fn kept_from_coordinator(&self, name: &str) -> bool {
        self.coordinating() && (self.coordinator.as_ref()).is_some_and(|mode| !mode.keeps(name))
    }

    pub(super) fn disabled_for(
        &self,
        name: &str,
        model: &str,
        server: Option<McpServer<'_>>,
    ) -> bool {
        let model = match model.is_empty() {
            true => self.launch_model.as_deref().unwrap_or(""),
            false => model,
        };
        self.withheld_by_agent(name)
            || self.kept_from_coordinator(name)
            // A sub-agent is offered Agent below the spawn depth limit, which its agent
            // exclusions keep (subagent-limits-print.json, nested-fg and depth-fg).
            || (name == agent::SPEC.name && self.agents == agent::Scope::Disabled)
            || (tasks::is_task(name) && !tasks::enabled_for(self.task_tools, model))
            || (name == question::SPEC.name && !self.capabilities.user_question)
            || ((name == plan::SPEC.name || name == plan::ENTER.name)
                && !self.capabilities.plan_approval)
            || (name == "Skill" && self.skills.is_none())
            || (name == "WebSearch" && self.web_search == web_search::Service::Off)
            // Monitor is the main conversation's alone, in print mode and in the shell (ADR
            // 0092), and a deny rule for the whole Bash tool takes it away too
            // (chunk-x81e5t9f.js, `bmt=[_s`), as a missing shell does: it is deferred, so that
            // the search for deferred tools must not find it.
            || (name == monitor::SPEC.name
                && (matches!(self.agents, agent::Scope::Child(_))
                    || self.shell_missing
                    || self.policy.disables("Bash", None)))
            // ScheduleWakeup paces the main conversation's loop: no sub-agent is offered it.
            || (name == wakeup::NAME && matches!(self.agents, agent::Scope::Child(_)))
            // A sub-agent in the background is offered no Cron tool, one in the foreground is
            // (coordinator-print.json: no background worker has them, the foreground sub-agent
            // of coord-no-background does; subagent-worktree-print.json, child-enter), and so is
            // a teammate (team-in-process-120x40.json, t-fail2).
            || (cron::is_tool(name)
                && (self.no_cron
                    || (matches!(self.agents, agent::Scope::Child(_))
                        && !self.foreground_child
                        && self.teammate.is_none())))
            // Workflow is the main conversation's, where the build runs scripts: a sub-agent is
            // offered none (fixtures/background/subagent-run-print.json, the sub-agent's
            // toolsOffered).
            || (name == workflow::SPEC.name
                && (!self.workflows || matches!(self.agents, agent::Scope::Child(_))))
            // The shell's child inherits the Client's capabilities, but both ListAgents and
            // AskUserQuestion are absent from its offer (list-agents-command-120x40.json,
            // expected.requests.subagentTools and subagent-run-120x40.json, request 4). A
            // foreground sub-agent is offered ListAgents (subagent-limits-print.json, depth-fg and
            // nested-fg).
            || (((name == messaging::LIST.name && !self.foreground_child)
                || name == question::SPEC.name)
                && matches!(self.agents, agent::Scope::Child(_)))
            // A deny rule takes a tool of the Session's servers away, but not one of a
            // definition's own, whose call it denies (agent-mcp-servers-print.json, session-deny
            // and inline-deny).
            || (self.policy.disables(name, server) && !self.owned_by_definition(name))
    }

    /// Whether `name` is a tool of a server that the definition of a sub-agent has of its own.
    fn owned_by_definition(&self, name: &str) -> bool {
        let mut tools = self.mcp_tools.iter();
        tools.any(|tool| tool.client != mcp_clients::SESSION && tool.spec.name == name)
    }

    pub fn set_skills(&mut self, mut catalog: Catalog) -> &Catalog {
        let listing = catalog.skill_listing();
        if let Some((previous, _)) = &self.skills {
            catalog.add_discovered(previous.discovered().to_vec());
        }
        &self.skills.insert((Arc::new(catalog), listing)).0
    }

    pub(crate) fn append_listings(&self, environment: &mut String, announcement: Option<&str>) {
        // A sub-agent's first request lists no agent types (subagent-limits-print.json,
        // nested-fg, request 2).
        let child = matches!(self.agents, agent::Scope::Child(_));
        let agents = (self.places.root().is_some() && !child && !self.disabled(agent::SPEC.name))
            .then_some(self.agent_list.as_str())
            .filter(|list| !list.is_empty());
        let team = self.team_block.as_deref().filter(|_| !child);
        let level = self.proactivity_text();
        for text in [
            self.skill_listing(),
            agents,
            announcement,
            level.as_deref(),
            team,
        ]
        .into_iter()
        .flatten()
        {
            environment.push_str("\n\n");
            environment.push_str(text);
        }
    }

    /// What `--proactivity` tells this conversation, which speaks of the tools it has, the
    /// deferred ones included.
    fn proactivity_text(&self) -> Option<String> {
        let has = |name: &str| !self.disabled(name);
        self.proactivity.map(|level| {
            level.text(proactivity::Tools {
                ask_user_question: has(question::SPEC.name),
                enter_plan_mode: has(plan::ENTER.name),
                schedule_wakeup: has(wakeup::NAME),
                cron_create: has(cron::CREATE.name),
            })
        })
    }

    fn skill_listing(&self) -> Option<&str> {
        self.skills
            .as_ref()
            .map(|(_, listing)| listing.as_str())
            .filter(|text| !text.is_empty() && !self.disabled("Skill"))
    }

    /// The built-in tools an init record lists, independent of a request's Model: every enabled
    /// built-in, deferred ones in full, and ToolSearch when discovery is available.
    pub fn listed(&self, shell: bool) -> Vec<ToolSpec> {
        if self.places.root().is_none() {
            return Vec::new();
        }
        let searching = !self.pool().is_empty();
        let mut tools = TOOLS
            .into_iter()
            .filter(|tool| tool.name != "ToolSearch" || searching)
            .filter(|tool| !self.disabled(tool.name))
            .filter(|tool| !needs_shell(tool.name) || shell)
            .chain(self.structured_spec())
            .collect::<Vec<_>>();
        tools.sort_by_key(|tool| tool.name);
        // A main conversation that runs as an agent lists its tools in declared order
        // (fixtures/background/agent-options-print.json, main-agent, init).
        if let Some(declared) = &self.agent_tools {
            tools.sort_by_key(|tool| declared.iter().position(|name| *name == tool.name));
        }
        tools
    }

    /// The StructuredOutput tool offered here: print mode's to the main conversation only,
    /// sorted by name among the built-in tools
    /// (fixtures/print/json-schema-structured-output.json, offeredTool), or a workflow agent's
    /// own to that agent.
    pub(super) fn structured_spec(&self) -> Option<ToolSpec> {
        let child = matches!(self.agents, agent::Scope::Child(_));
        self.structured
            .as_ref()
            .filter(|structured| structured.is_agents() == child)
            .map(|structured| structured.spec)
    }

    /// Whether the StructuredOutput tool here is a workflow agent's.
    pub(super) fn structured_for_agent(&self) -> bool {
        (self.structured.as_ref()).is_some_and(structured_output::Structured::is_agents)
    }

    /// Whether SendMessage takes a team's protocol messages here: with agent teams on, except in
    /// a teammate launched alone, whose lead's side of the protocol is not in its process.
    pub(super) fn takes_protocol(&self) -> bool {
        self.teams && self.team_block.is_none()
    }

    /// SendMessage as this conversation is offered it. A sub-agent reaches the main conversation by
    /// its name, but a teammate its lead.
    pub(super) fn send_spec(&self) -> ToolSpec {
        let by_agent = matches!(self.agents, agent::Scope::Child(_)) && self.teammate.is_none();
        messaging::send_spec(self.takes_protocol(), by_agent)
    }

    /// Current definitions without a request's Model. Discovery keeps unloaded schemas out of the
    /// list while the existing permission checks still govern every call. With tool search
    /// off, server tools follow the built-in tools in server configuration order
    /// (measurement n99, evidence 1d956e57).
    pub fn offered(&self, shell: bool) -> Vec<ToolSpec> {
        self.offered_for(shell, "")
    }

    /// The definitions a request to `model` offers. A Model without tool search gets the same
    /// list as with tool search switched off: no ToolSearch, nothing deferred, and server tools
    /// after the built-in tools in server configuration order.
    pub fn offered_for(&self, shell: bool, model: &str) -> Vec<ToolSpec> {
        if self.places.root().is_none() {
            return Vec::new();
        }
        let searching = self.searching(model);
        let mut tools = TOOLS
            .into_iter()
            .filter(|tool| tool.name != "ToolSearch" || searching)
            .filter(|tool| {
                !searching || !deferred(tool.name) || self.discovery.loaded.contains(tool.name)
            })
            .filter(|tool| !self.disabled_for(tool.name, model, None))
            .filter(|tool| !needs_shell(tool.name) || shell)
            .chain(
                self.structured_spec()
                    .filter(|_| !self.structured_for_agent()),
            )
            .collect::<Vec<_>>();
        let mut spec = match self.teammate {
            // A teammate's sub-agents run within their calls, and theirs too.
            Some(_) => Some(agent::WITHIN),
            None if agent::defines_fork(&self.agent_files) => {
                Some(agent::without_fork(self.agent_spec.unwrap_or(agent::SPEC)))
            }
            None => self.agent_spec,
        };
        if self.teams {
            spec = Some(agent::teamed(spec.unwrap_or(agent::SPEC)));
        }
        if let Some(send) = (tools.iter_mut()).find(|tool| tool.name == messaging::SEND.name) {
            *send = self.send_spec();
        }
        if self.team_block.is_some() {
            spec = Some(super::team::nameless(spec.unwrap_or(agent::SPEC)));
        }
        if let Some(spec) = spec {
            if let Some(agent) = tools.iter_mut().find(|tool| tool.name == agent::SPEC.name) {
                *agent = spec;
            }
        }
        if let Some(spec) = self.workflow_spec {
            if let Some(tool) = tools.iter_mut().find(|tool| tool.name == spec.name) {
                *tool = spec;
            }
        }
        if let Some(bash) = tools
            .iter_mut()
            .find(|tool| self.no_background && tool.name == BASH_FOREGROUND.name)
        {
            *bash = BASH_FOREGROUND;
        }
        if let Some(question) = tools
            .iter_mut()
            .find(|tool| tool.name == question::SPEC.name)
        {
            *question = self.question_format.spec();
        }
        // In coordinator mode the Skill tool says that the coordinator's own call only reads.
        if let Some(skill) =
            (tools.iter_mut()).find(|tool| tool.name == "Skill" && self.coordinator.is_some())
        {
            *skill = coordinator::skill_spec(*skill);
        }
        // The shell's Monitor states the shell's cap (ADR 0092).
        if let Some(watch) = (tools.iter_mut())
            .find(|tool| tool.name == monitor::SPEC.name && self.entrypoint == Entrypoint::Shell)
        {
            *watch = monitor::SHELL;
        }
        tools.sort_by_key(|tool| tool.name);
        if searching {
            tools.extend(
                self.enabled_mcp(model)
                    .filter(|t| self.discovery.loaded.contains(t.name)),
            );
            tools.sort_by_key(|tool| tool.name);
        } else {
            // A tool a list change added is not offered without tool search: unrecorded, this
            // keeps the definitions the Model has.
            tools.extend(
                self.enabled_mcp(model)
                    .filter(|tool| !self.mcp_added.contains(tool.name)),
            );
        }
        if let Some(declared) = &self.agent_tools {
            tools.sort_by_key(|tool| declared.iter().position(|name| *name == tool.name));
        }
        // An observer's ObserverReport follows its other tools (observer-print.json, one).
        if self.observer {
            tools.retain(|tool| tool.name != agent::observers::SPEC.name);
            tools.push(agent::observers::SPEC);
        }
        // A workflow agent's StructuredOutput comes after its other tools
        // (fixtures/background/workflow-schema-print.json, valid).
        tools.extend(
            self.structured_spec()
                .filter(|_| self.structured_for_agent()),
        );
        tools
    }

    /// Adds the server tools a list change brought, and returns the announcement of those
    /// ToolSearch finds for `model`, the Model of the running Turn: an added system-role message
    /// naming only the new tools
    /// (fixtures/protocols/mcp-http-sse-response-and-list-changed-print.json
    /// cases[1].expect.providerRequests). A tool it does not announce is announced later
    /// ([`Judgement::announce_added`]).
    pub(super) fn add_mcp_tools(
        &mut self,
        specs: Vec<mcp::Definition>,
        model: &str,
    ) -> Option<String> {
        self.mcp_added
            .extend(specs.iter().map(|tool| tool.spec.name));
        self.mcp_unannounced
            .extend(specs.iter().map(|tool| tool.spec.name));
        self.mcp_tools.extend(specs);
        self.announce_added(model)
    }

    /// The announcement, in the recorded form, of the added server tools not announced yet that
    /// ToolSearch finds for `model`, the Model of the running Turn; from then they are callable.
    /// None when the Model has no tool search or finds none of them: no empty announcement.
    pub(super) fn announce_added(&mut self, model: &str) -> Option<String> {
        self.take_announcement(model, false)
            .map(|names| format!("{}{}", tool_search::NOW_AVAILABLE, names))
    }

    /// The first prompt after background startup names newly discoverable sign-in tools.
    pub(crate) fn announce_sign_in(&mut self, model: &str) -> Option<String> {
        self.take_announcement(model, true).map(|names| format!(
            "These MCP sign-in tools are now available through ToolSearch. Load their schemas before calling them:\n{names}"
        ))
    }

    fn sign_in_names(&self) -> Vec<&'static str> {
        self.mcp_tools
            .iter()
            .filter(|definition| definition.is_auth_tool)
            .map(|definition| definition.spec.name)
            .collect()
    }

    fn take_announcement(&mut self, model: &str, sign_in_only: bool) -> Option<String> {
        if self.mcp_unannounced.is_empty() || !self.searching(model) {
            return None;
        }
        let found = self
            .pool_for(model)
            .into_iter()
            .map(|tool| tool.name)
            .filter(|name| self.mcp_unannounced.contains(name))
            .filter(|name| {
                !sign_in_only
                    || self
                        .mcp_tools
                        .iter()
                        .any(|tool| tool.is_auth_tool && tool.spec.name == *name)
            })
            .collect::<Vec<_>>();
        if found.is_empty() {
            return None;
        }
        for name in &found {
            self.mcp_unannounced.remove(name);
        }
        Some(found.join("\n"))
    }
}

/// What `/add-dir` makes of `entry` in `places`: the folder it names, from the project root, or
/// `~` or `~/` from the home directory, and whether it can be added. `~\` stays relative, and a
/// bare tilde names home (both measured on 2026-12-14, ticket 41). `exists` and `is_dir` tell
/// what is on disk (fixtures/settings/add-dir-120x40-and-print.json, errors; a folder already
/// added, or inside a working directory, by static reading of the comparator's bundle,
/// chunk-3q0hzbrw.js).
pub fn folder(
    places: &Places,
    entry: &str,
    exists: impl Fn(&Path) -> bool,
    is_dir: impl Fn(&Path) -> bool,
) -> Folder {
    let path = places.directory(entry);
    let root = |dir: &Path| places.root() == Some(dir);
    if let Some(working) = places
        .working
        .iter()
        .find(|dir| permission::same_path(dir, &path))
    {
        return Folder::Working {
            root: root(working),
            path,
        };
    }
    if !exists(&path) {
        return Folder::Missing(path);
    }
    if !is_dir(&path) {
        return Folder::File(path);
    }
    match places.holding(&path) {
        Some(working) => Folder::Within {
            root: root(working),
            working: working.to_path_buf(),
            path,
        },
        None => Folder::New(path),
    }
}

/// What the Session last saw of each file it read or changed. A Read replaces the earlier
/// state, and so does a Write or an Edit that was made (static reading of the comparator's
/// bundle, chunk-951pchen.js and chunk-apeq4vjx.js).
#[derive(Clone, Default)]
pub(super) struct Reads(Vec<(PathBuf, ReadFile)>);

/// The state kept for one file: a hash of all its bytes as they were then, also after a Read
/// of a range of lines, so that a change outside the range is noticed; and whether the Model's
/// context holds the whole file as it was then. No hash for a file only marked as read.
#[derive(Clone, Default)]
pub(super) struct ReadFile {
    hash: Option<u64>,
    pub(super) in_context: bool,
}

impl Reads {
    /// The state kept for `path`, ignoring case as Windows does.
    pub(super) fn get(&self, path: &Path) -> Option<&ReadFile> {
        self.0
            .iter()
            .find(|(known, _)| permission::same_path(known, path))
            .map(|(_, file)| file)
    }

    /// The state kept for `path`, an empty one when there was none.
    pub(super) fn push(&mut self, path: impl AsRef<Path>) -> &mut ReadFile {
        let path = path.as_ref();
        let known = |(known, _): &(PathBuf, ReadFile)| permission::same_path(known, path);
        let at = match self.0.iter().position(known) {
            Some(at) => at,
            None => {
                self.0.push((path.to_path_buf(), ReadFile::default()));
                self.0.len() - 1
            }
        };
        &mut self.0[at].1
    }

    /// Keeps `bytes` as what the Session last saw of the file at `path`.
    pub(super) fn remember(&mut self, path: &Path, bytes: &[u8], in_context: bool) {
        *self.push(path) = ReadFile {
            hash: Some(content_hash(bytes)),
            in_context,
        };
    }

    /// Whether the file at `path`, which holds `bytes` now, differs from what the Session last
    /// saw of it. The comparator looks at the modification time first and at the content only
    /// after a whole Read (static reading, chunk-apeq4vjx.js); Ryuzi compares the content alone.
    pub(super) fn changed(&self, path: &Path, bytes: &[u8]) -> bool {
        self.get(path)
            .and_then(|file| file.hash)
            .is_some_and(|hash| hash != content_hash(bytes))
    }
}

/// A hash of a file's bytes, kept in place of the bytes to tell whether they changed.
fn content_hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

impl<E: Effects> Actions<E> {
    pub fn new(policy: Policy, places: Places, effects: E) -> Actions<E> {
        let shell_missing = !effects.has_shell();
        let workflows = effects.workflow_runner().is_some();
        Actions {
            agents: agent::Runner::default(),
            #[cfg(any(test, feature = "testing"))]
            steps: None,
            judgement: Arc::new(Mutex::new(Judgement {
                agents: agent::Scope::Disabled,
                active_agent: None,
                agent_list: String::new(),
                agent_files: Arc::default(),
                built_ins: Vec::new(),
                agent_spec: None,
                workflow_spec: None,
                no_background: false,
                agent_tools: None,
                agent_exclusions: Vec::new(),
                server_exclusions: Vec::new(),
                clamp: None,
                declared_modes: Vec::new(),
                held_to: None,
                silent_observer: false,
                asks_nobody: false,
                foreground_child: false,
                teammate: None,
                teams: false,
                team_block: None,
                observer: false,
                task_tools: Default::default(),
                launch_model: None,
                task_list: Default::default(),
                mcp_tools: Vec::new(),
                mcp_added: Default::default(),
                mcp_unannounced: Default::default(),
                mcp_pending: Vec::new(),
                mcp_connecting: Vec::new(),
                mcp_instructions: String::new(),
                untold_guidance: Vec::new(),
                skills: None,
                capabilities: ClientCapabilities::none(),
                entrypoint: Entrypoint::Print,
                policy,
                places,
                root_granted: None,
                mode_revision: 0,
                mode_changed: false,
                web_search: web_search::Service::default(),
                question_format: Default::default(),
                plan: Default::default(),
                discovery: Default::default(),
                shell_missing,
                command_diffs: None,
                workflows,
                orchestration: Switches::default(),
                structured: None,
                coordinator: None,
                cron: Default::default(),
                no_cron: false,
                safe_mode: false,
                keep_loops: false,
                persistent_loops: false,
                proactivity: None,
                worktree: None,
                own_worktree: None,
                moved: None,
                background: None,
            })),
            effects,
            mcp: Default::default(),
            expand_skill: None,
            find_skills: None,
            skill_body: None,
            dangerous_removal: false,
            safety_check: false,
            asks_as_bash: false,
            read: Reads::default(),
            proposed: None,
            reviewed: None,
            tap: None,
            attachments: None,
            tool_results: None,
            timeouts: Timeouts::default(),
            plan_profile: None,
            session: None,
            had: Default::default(),
            tasks: Vec::new(),
            board: Default::default(),
            agent_owner: None,
            taken: Default::default(),
            untold: Vec::new(),
            starter: None,
            mate_starter: None,
            arrivals: std::sync::mpsc::channel(),
            agreed: None,
            moved: None,
            pictured: None,
            plugins: Vec::new(),
            workflows: Default::default(),
            mcp_tasks: Default::default(),
            result_limits: Default::default(),
            result_counter: Default::default(),
            workflow_agents: None,
            workflow_records: None,
            goes_on_after_no: false,
        }
    }

    pub fn with_skills(mut self, catalog: Catalog, expand: ExpandSkill, find: FindSkills) -> Self {
        self.judged().set_skills(catalog);
        self.expand_skill = Some(expand);
        self.find_skills = Some(find);
        self
    }

    pub fn with_tool_search(self, var: impl Fn(&str) -> Option<String>) -> Self {
        self.judged().discovery.disabled = var("ENABLE_TOOL_SEARCH").as_deref() == Some("false");
        self
    }

    /// Takes the switches of the Cron tools and of /loop from the environment (ADR 0004), each
    /// on for a true value: RYUZI_DISABLE_CRON turns the tools and /loop off, RYUZI_SAFE_MODE
    /// leaves the jobs on disk alone, RYUZI_LOOP_KEEPALIVE and RYUZI_LOOP_PERSISTENT change how a
    /// loop goes on.
    pub fn with_cron(self, var: impl Fn(&str) -> Option<String>) -> Self {
        let on = |name| {
            let value = var(name).map(|value| value.trim().to_ascii_lowercase());
            value.is_some_and(|value| matches!(value.as_str(), "1" | "true" | "yes" | "on"))
        };
        {
            let mut judged = self.judged();
            judged.no_cron = on("RYUZI_DISABLE_CRON");
            judged.safe_mode = on("RYUZI_SAFE_MODE");
            judged.keep_loops = on("RYUZI_LOOP_KEEPALIVE");
            judged.persistent_loops = on("RYUZI_LOOP_PERSISTENT");
        }
        self
    }

    /// The level of `--proactivity` the Session's conversations are told.
    pub fn with_proactivity(self, level: Option<proactivity::Level>) -> Self {
        self.judged().proactivity = level;
        self
    }

    /// Shows what commands change in the files of their repository, or does not: as
    /// `RYUZI_BASH_EDIT_DIFF` says, else as the settings say in `setting`.
    pub fn with_command_diffs(
        self,
        setting: Option<bool>,
        var: impl Fn(&str) -> Option<String>,
    ) -> Self {
        let said = var("RYUZI_BASH_EDIT_DIFF").and_then(|value| {
            match value.trim().to_ascii_lowercase().as_str() {
                "1" | "true" | "yes" | "on" => Some(true),
                "0" | "false" | "no" | "off" => Some(false),
                _ => None,
            }
        });
        self.judged().command_diffs = said.or(setting);
        self
    }

    /// Takes the format of AskUserQuestion's option previews from the environment.
    pub fn with_question_previews(self, var: impl Fn(&str) -> Option<String>) -> Self {
        self.judged().question_format = question::Format::from_env(var);
        self
    }

    /// Offers the main conversation the StructuredOutput tool for `schema`: print mode's
    /// `--json-schema`.
    pub fn set_structured_output(&self, schema: serde_json::Value) {
        let patterns = self.effects.patterns();
        self.judged().structured = Some(structured_output::Structured::new(schema, patterns));
    }

    /// The attempts of the Turn that starts now, when the Session offers StructuredOutput.
    pub(in crate::application) fn structured_turn(&self) -> Option<structured_output::Turn> {
        let judged = self.judged();
        judged
            .structured
            .as_ref()
            .map(structured_output::Structured::begin)
    }

    /// The attempts of the workflow agent that starts now, when its call gave a schema.
    pub(super) fn structured_agent_turn(&self) -> Option<structured_output::Turn> {
        let judged = self.judged();
        judged
            .structured
            .as_ref()
            .filter(|structured| structured.is_agents())
            .map(structured_output::Structured::begin)
    }

    /// The StructuredOutput tool, to run a call outside the judgement's lock.
    pub(super) fn structured(&self) -> Option<structured_output::Structured> {
        self.judged().structured.clone()
    }

    pub fn set_task_tools(&self, model: Option<&str>, var: impl Fn(&str) -> Option<String>) {
        let mut judged = self.judged();
        judged.task_tools = tasks::switches(var);
        judged.launch_model = model.filter(|model| !model.is_empty()).map(str::to_owned);
    }

    /// A non-planning launch closes any planning instructions still in history. The next prompt
    /// tells where the Session works when the history says elsewhere.
    pub fn reopen_tools(&mut self, reopened: &crate::domain::journal::Reopened) {
        self.restore_tools(&reopened.records);
        let entered = self.judged().worktree.clone();
        let told = &reopened.history;
        let moved = worktree::resuming::update(told, &self.cwd(), entered.as_ref());
        let mut judged = self.judged();
        judged.moved = moved;
        judged.task_list = tasks::List::from_saved(reopened.tasks.clone());
        judged.plan.exit_pending =
            judged.shell_mode() != Mode::Plan && plan::reminders(&reopened.history).count > 0;
    }

    pub fn restore_tools(&self, records: &[crate::domain::journal::Record]) {
        use crate::domain::journal::Record;
        if let Some(profile) = &self.plan_profile {
            self.restore_plan(profile, records);
        }
        let no_response = Message::AssistantBlocks(Vec::new());
        let messages = records.iter().filter_map(|record| match record {
            Record::Message(message) | Record::Prompt { message, .. } => Some((message, &[][..])),
            Record::InvalidResultFlags { message, indices } => Some((message, indices.as_slice())),
            Record::NoResponse => Some((&no_response, &[][..])),
            _ => None,
        });
        let mut judged = self.judged();
        let pool = judged.pool();
        judged.discovery.restore(messages, &pool);
    }

    pub fn restore_messages<'a>(&self, messages: impl Iterator<Item = &'a Message>) {
        let mut judged = self.judged();
        let pool = judged.pool();
        judged
            .discovery
            .restore(messages.map(|m| (m, &[][..])), &pool);
    }

    pub fn with_web_search(self, service: web_search::Service) -> Self {
        self.judged().web_search = service;
        self
    }

    /// The folders the running Session saves its tools' long outputs in, which Read, Grep and
    /// Glob may read without the outside question: the commands' and the fetches' folders, each
    /// only when it is `{sessionId}/tool-results` for the Session's own identifier. A sub-agent
    /// runs on its parent's Actions, so its rounds save in and read this same folder. An
    /// identifier holding a separator or naming `.` or `..` has none.
    pub(super) fn own_results(&self) -> Vec<PathBuf> {
        let Some((id, folder)) = &self.session else {
            return Vec::new();
        };
        if id.is_empty() || id == "." || id == ".." || id.contains(['/', '\\']) {
            return Vec::new();
        }
        let own = |dir: &&PathBuf| {
            dir.file_name() == Some("tool-results".as_ref())
                && dir.parent().and_then(Path::file_name) == Some(id.as_ref())
        };
        let mut folders: Vec<PathBuf> = [Some(folder), self.tool_results.as_ref()]
            .into_iter()
            .flatten()
            .filter(own)
            .cloned()
            .collect();
        folders.dedup();
        folders
    }

    /// The policy and places calls are judged against, shared with whoever shows or changes them
    /// while a Turn runs.
    pub fn judgement(&self) -> SharedJudgement {
        self.judgement.clone()
    }

    pub(super) fn judged(&self) -> MutexGuard<'_, Judgement> {
        let mut child = judged(&self.judgement);
        if let Some(live) = &self.agents.live {
            // Keep discovery and file restrictions local. Refresh the session
            // state on every check, including a recheck after a hook or prompt.
            let session = judged(live);
            child.policy.clone_from(&session.policy);
            child.places.clone_from(&session.places);
            if let Some(root) = &self.agents.worktree_root {
                match child.places.working.first_mut() {
                    Some(place) => place.clone_from(root),
                    None => child.places.working.push(root.to_path_buf()),
                }
            }
            child.mode_revision = session.mode_revision;
            child.root_granted = session.root_granted;
            child.plan.clone_from(&session.plan);
            child.enter_declared_modes();
        }
        child
    }

    /// The judgement whose task list the calls of these Actions work on: the Session's for a
    /// sub-agent that shares it.
    pub(super) fn task_judgement(&self) -> MutexGuard<'_, Judgement> {
        match &self.agents.live {
            Some(live) if self.agents.shares_tasks => judged(live),
            _ => self.judged(),
        }
    }

    /// Attaches what `attachments` finds after each read that runs.
    pub fn attach_with(&mut self, attachments: Box<dyn Attachments + Send>) {
        self.attachments = Some(attachments);
    }

    pub fn keep_tool_results_in(&mut self, folder: Option<PathBuf>) {
        self.tool_results = folder;
    }

    /// The folder the Actions keep their tool results in.
    #[cfg(test)]
    pub(in crate::application) fn kept_tool_results(&self) -> Option<&Path> {
        self.tool_results.as_deref()
    }

    /// The Session the Actions run calls for, and the folder its long outputs are saved in.
    #[cfg(test)]
    pub(in crate::application) fn session_results(&self) -> Option<(&str, &Path)> {
        (self.session.as_ref()).map(|(id, folder)| (id.as_str(), folder.as_path()))
    }

    #[cfg(test)]
    pub fn grant_directory(&mut self, directory: PathBuf) -> bool {
        judged(&self.judgement).places.add(directory)
    }

    /// Replace grants in place so the policy editor and tool inventory see the
    /// same launch settings as the next Turn. `places` begin in the folder of the launch: the
    /// Session is in no worktree.
    pub fn restore_permissions(
        &mut self,
        policy: Policy,
        places: Places,
        service: web_search::Service,
    ) {
        self.proposed = None;
        self.moved = None;
        let mut judged = self.judged();
        judged.worktree = None;
        if let (Some(background), Some(root)) = (&mut judged.background, places.root()) {
            let held = (background.fence.take()).map(|(tree, _)| self.effects.place(&tree));
            background.fence = isolation::launched_in(&self.effects.place(root), held.as_ref());
        }
        judged.policy = policy;
        judged.places = places;
        judged.web_search = service;
        judged.root_granted = None;
        judged.plan = Default::default();
    }

    /// Compaction removes the Model's view while preserving the evidence
    /// used by the read and change checks (clearForCompaction).
    pub fn compact_reads(&mut self) {
        for (_, file) in &mut self.read.0 {
            file.in_context = false;
        }
    }

    /// Drops the read state that belonged to the previous Session. Its grants stay, as the
    /// comparator keeps them through /clear: the mode, the Session's allow rules and every
    /// working directory added at launch, by a prompt's choice or by /add-dir (measured on the
    /// pinned 2.1.337 on 2026-12-14; ticket 34's comment of that day). The sub-agents that run go
    /// on unlisted, and what they send the main conversation reaches the next one.
    pub fn clear_session(&mut self) {
        self.agents.discard_resumed();
        self.observe_anew();
        // The roster is the Session's (ADR 0093; /clear with teammates is not measured).
        self.agents.team.stop_all();
        self.agents.known = Default::default();
        // Unmeasured: /clear starts a new Session with no loaded definitions.
        {
            let mut judged = self.judged();
            judged.discovery.clear();
            judged.mcp_connecting.clear();
            for name in judged.sign_in_names() {
                judged.mcp_added.remove(name);
                judged.mcp_unannounced.remove(name);
            }
        }
        self.judged().task_list = Default::default();
        self.judged().plan.clear();
        self.judged().moved = None;
        if let Some((catalog, _)) = &mut self.judged().skills {
            Arc::make_mut(catalog).clear_discovered();
        }
        self.read = Reads::default();
        if let Some(attachments) = &mut self.attachments {
            attachments.clear_session();
        }
    }

    /// The additional working directories the environment message of a new Session names:
    /// those of the places and, once an answer granted the primary one, that one too, where the
    /// grant put it. The comparator lists it there after /clear (the same measurement).
    pub fn advertised(&self) -> Vec<PathBuf> {
        let judged = self.judged();
        let mut additional = judged.places.additional().to_vec();
        if let (Some(at), Some(root)) = (judged.root_granted, judged.places.root()) {
            additional.insert(at.min(additional.len()), root.to_path_buf());
        }
        additional
    }

    /// The files the read `call` that ran attaches, each with its text.
    pub(super) fn after_read(&mut self, call: &ToolUse) -> Vec<(PathBuf, String)> {
        let Some(path) = call.text("file_path") else {
            return Vec::new();
        };
        let path = self.judged().places.resolve(Path::new(path));
        match &mut self.attachments {
            Some(attachments) => attachments.after_read(&path),
            None => Vec::new(),
        }
    }

    /// Loads the skills found beside the file `call` read, announces those the Model can load,
    /// and gives each folder that had such skills with their names.
    pub(super) fn discover_skills(
        &self,
        call: &ToolUse,
        announcements: &mut Vec<Message>,
    ) -> Vec<(PathBuf, Vec<String>)> {
        let mut found = Vec::new();
        let (Some(find), Some(path)) = (self.find_skills, call.text("file_path")) else {
            return found;
        };
        let places = self.places();
        let Some(root) = places.root() else {
            return found;
        };
        if self.judged().disabled("Skill") {
            return found;
        }
        for (folder, skills) in find(root, &places.resolve(Path::new(path))) {
            let mut judged = self.judged();
            let (catalog, _) = judged.skills.as_mut().expect("Skill offered");
            let added = Arc::make_mut(catalog).add_discovered(skills);
            let loadable: Vec<String> = (added.iter())
                .filter(|skill| skill.file.as_ref().is_some_and(|f| f.model_invocable))
                .map(|skill| skill.name.clone())
                .collect();
            if !loadable.is_empty() {
                found.push((folder.clone(), loadable));
            }
            let folder = folder.display().to_string();
            let slash = folder.replace(std::path::MAIN_SEPARATOR, "/");
            let mut lines = String::new();
            for skill in added {
                if skill.file.as_ref().is_some_and(|f| f.model_invocable) {
                    lines.push_str(&format!(
                        "\n- {}: {} ({slash}/)",
                        skill.name, skill.description
                    ));
                }
            }
            if !lines.is_empty() {
                announcements.push(Message::System(format!(
                    "Skills were found in {folder} after a file beside it was read. They can be \
                     loaded with the Skill tool like the ones listed before.\n{lines}"
                )));
            }
        }
        found
    }

    /// `path` as the transcript names it: relative to the working directory when it is inside
    /// it.
    pub(super) fn shown(&self, path: &Path) -> String {
        let judged = self.judged();
        judged
            .places
            .root()
            .and_then(|root| path.strip_prefix(root).ok())
            .unwrap_or(path)
            .display()
            .to_string()
    }

    /// Whether `path` was read, or written, in this Session, ignoring case as Windows does.
    pub(super) fn was_read(&self, path: &Path) -> bool {
        self.read.get(path).is_some()
    }

    /// Whether a Write or an Edit of the existing file at `path` must be refused with
    /// [`NOT_READ`]. Write always requires a prior Read for an existing notebook. Otherwise,
    /// where Read needs no permission prompt, the file can be changed unread
    /// (fixtures/authorization/write-over-and-edit-failures-print.json,
    /// unread.txt in acceptEdits; edit-write-remaining-print.json, the unread Edit); where it may
    /// not, the change is refused (add-dir-120x40-and-print.json, an Edit outside the working
    /// directories in acceptEdits). Static reading of the comparator's bundle, chunk-apeq4vjx.js,
    /// gives the rule for both tools; evidence 8aa03ee0-9b4c-4b9f-a9cc-d320225e62cc measured it
    /// outside any fixture for a Write and an Edit outside the working directories in the default
    /// mode, acceptEdits and bypassPermissions, and under a Read ask rule in acceptEdits.
    pub(super) fn unread_refused(&self, tool: &str, path: &Path) -> bool {
        if self.was_read(path) {
            return false;
        }
        // Write cannot skip Read for a notebook, even with Read permission. Seeing its
        // cells counts here even though Edit lacks the full JSON in context.
        if tool == "Write"
            && Path::new(path.to_string_lossy().trim_end_matches(['.', ' ']))
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("ipynb"))
        {
            return true;
        }
        !self.can_read(path)
    }

    pub(super) fn can_read(&self, path: &Path) -> bool {
        // Release the lock before resolving paths through the effects.
        let judged = self.judged().clone();
        matches!(self.file_read(&judged, path, &[]), Decision::Allow(_))
    }

    /// The bytes of the file at `path`, none when there is no file there or it cannot be read.
    pub(super) fn bytes(&mut self, path: &Path) -> Option<Vec<u8>> {
        match self.effects.exists(path) {
            true => self.effects.read(path).ok(),
            false => None,
        }
    }

    pub fn mode(&self) -> Mode {
        self.judged().shell_mode()
    }

    /// The mode, when it was ever changed to another one since the launch, also when it is back.
    pub fn changed_mode(&self) -> Option<Mode> {
        let judged = self.judged();
        judged.mode_changed.then(|| judged.shell_mode())
    }

    #[cfg(test)]
    pub(super) fn set_mode(&mut self, mode: Mode) {
        self.judged().policy.mode = mode;
    }

    /// ADR 0041: ordinary interactive calls in plan mode use default permission checks.
    pub fn set_shell_mode(&mut self, mode: Mode) {
        self.judged().cycle_to(mode);
    }

    /// The places calls are judged against now.
    pub fn places(&self) -> Places {
        self.judged().places.clone()
    }

    /// Whether the effects have a shell to run Bash in.
    pub fn has_shell(&self) -> bool {
        self.effects.has_shell()
    }

    /// Takes up the plugins the launch loaded, each by its name and its folder: a Workflow call
    /// can name their workflows (F12 R66). A plugin the settings turn off is not among them.
    pub fn set_plugins(&mut self, plugins: Vec<(String, PathBuf)>) {
        self.plugins = plugins;
    }

    /// Takes up the workflow switches, once the Workflow tool's guidance is chosen: whether it
    /// is offered, and the size guideline its description ends with.
    pub fn set_orchestration(&mut self, switches: Switches) {
        let mut judged = self.judged();
        judged.workflows &= switches.on;
        judged.orchestration = switches;
        if let Some(guideline) = switches.guideline() {
            let mut spec = judged.workflow_spec.unwrap_or(workflow::SPEC);
            spec.description =
                structured_output::interned(format!("{}\n\n{guideline}", spec.description));
            judged.workflow_spec = Some(spec);
        }
    }

    /// The workflow switches in force.
    pub fn orchestration(&self) -> Switches {
        self.judged().orchestration
    }

    /// The definitions offered for this Session now.
    pub fn offered(&self) -> Vec<ToolSpec> {
        let shell = self.effects.has_shell();
        self.judged().offered(shell)
    }

    /// The active catalog, including skills discovered since launch.
    pub fn skill_catalog(&self) -> Option<Arc<Catalog>> {
        self.judged()
            .skills
            .as_ref()
            .map(|(catalog, _)| catalog.clone())
    }

    /// Whether the main conversation is a coordinator's.
    pub fn coordinating(&self) -> bool {
        self.judged().coordinating()
    }

    /// The built-in tools an init record lists, independent of any request's Model.
    pub fn listed(&self) -> Vec<ToolSpec> {
        let shell = self.effects.has_shell();
        self.judged().listed(shell)
    }

    pub fn available(&self, name: &str) -> bool {
        let judged = self.judged();
        self.available_in(name, &judged, "")
    }

    pub(super) fn callable(&self, name: &str, judged: &Judgement, model: &str) -> bool {
        !judged.agents.omits(name) && self.available_in(name, judged, model)
    }

    pub(super) fn available_in(&self, name: &str, judged: &Judgement, model: &str) -> bool {
        let server = judged.mcp_server(name);
        judged.places.root().is_some()
            && (server.is_some()
                || TOOLS.iter().any(|tool| tool.name == name)
                || judged.structured_spec().is_some_and(|tool| tool.name == name)
                || (judged.observer && name == agent::observers::SPEC.name))
            && !judged.disabled_for(name, model, server)
            // A server tool a list change added is given to the Model only through tool search
            // ([`Judgement::offered_for`]): without it, it is as unknown as any other name. Until
            // it has been announced, it is unknown with tool search too.
            && (!judged.mcp_added.contains(name)
                || (judged.searching(model) && !judged.mcp_unannounced.contains(name)))
            && (name != "ToolSearch" || !judged.pool_for(model).is_empty())
            && (!needs_shell(name) || self.effects.has_shell())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{places, Memory};
    use super::*;

    /// The primary working directory an answer granted is named among the additional ones of
    /// the next Session's environment message, where the grant put it, and a grant of it after
    /// the clear announces nothing: the comparator's first request after /clear lists it under
    /// ' - Additional working directories:', and its next grant sends no update (the same
    /// measurement).
    #[test]
    #[cfg(windows)]
    fn a_granted_primary_directory_is_named_after_a_clear() {
        let root = PathBuf::from(r"D:\p\ws");
        let [first, last] = ["first", "last"].map(|name| Path::new(r"D:\q").join(name));
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), places(), &mut memory);
        assert_eq!(actions.advertised(), Vec::<PathBuf>::new());
        actions.judged().accept(&Offer::Directory(first.clone()));
        assert_eq!(
            actions.judged().accept(&Offer::Directory(root.clone())),
            (Grant::Rule(Source::Session), Some(root.clone()))
        );
        actions.judged().accept(&Offer::Directory(last.clone()));
        actions.clear_session();
        assert_eq!(actions.advertised(), [first, root.clone(), last]);
        assert_eq!(
            actions.judged().accept(&Offer::Directory(root)),
            (Grant::Rule(Source::Session), None)
        );
    }

    /// The granted primary directory stays where its grant put it among the additional ones
    /// when the /permissions panel removes a folder granted before it, one granted after it, or
    /// every one of them. The comparator keeps all granted folders in one map in the order of
    /// their grants (chunk-ck34z4n7.js, `additionalWorkingDirectories:new Map`); what it lists
    /// after such a removal was read there, not measured.
    #[test]
    fn a_granted_primary_directory_keeps_its_place_when_folders_are_removed() {
        use crate::application::policy::{Editor, Files, NotSaved};
        use crate::domain::permission::Kind;

        struct NoFiles;
        impl Files for NoFiles {
            fn add_rule(&mut self, _: Source, _: Kind, _: &Rule) -> Result<(), NotSaved> {
                unreachable!()
            }
            fn delete_rule(&mut self, _: Source, _: Kind, _: &Rule) -> Result<(), NotSaved> {
                unreachable!()
            }
            fn remember_directory(&mut self, _: &Path) -> Result<(), NotSaved> {
                unreachable!()
            }
            fn exists(&self, _: &Path) -> bool {
                unreachable!()
            }
            fn is_dir(&self, _: &Path) -> bool {
                unreachable!()
            }
        }

        let base = places();
        let root = base.root().unwrap().to_path_buf();
        let [first, last, extra] = ["first", "last", "extra"].map(PathBuf::from);
        let mut memory = Memory::default();
        let mut actions = Actions::new(Policy::default(), base, &mut memory);
        let mut editor = Editor::new(actions.judgement(), Box::new(NoFiles));
        for dir in [&first, &root, &last, &extra] {
            actions.judged().accept(&Offer::Directory(dir.clone()));
        }

        assert!(editor.remove_directory(&extra));
        actions.clear_session();
        assert_eq!(
            actions.advertised(),
            [first.clone(), root.clone(), last.clone()]
        );
        assert!(editor.remove_directory(&first));
        actions.clear_session();
        assert_eq!(actions.advertised(), [root.clone(), last.clone()]);
        assert!(editor.remove_directory(&last));
        actions.clear_session();
        assert_eq!(actions.advertised(), std::slice::from_ref(&root));
        actions.judged().accept(&Offer::Directory(first.clone()));
        assert_eq!(actions.advertised(), [root, first]);
    }
}
