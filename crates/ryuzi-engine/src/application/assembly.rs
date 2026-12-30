//! Session assembly (ADR 0063): one function opens a Session for any client from its launch
//! inputs and the answers it declared it can give. It builds the Places and the Policy, the
//! Actions, the hooks, the tool servers, the agents, the instruction context and the Chat, and
//! returns the notices a client shows about what it withheld, as values the client words.
//! Settings, hooks, tool servers, agent files and instruction files are reached through the ports
//! below, which the engine's adapters implement. Two Session steps follow the opening: binding the
//! journal recorder, and replacing the Chat for a recorded route that is no longer available. The
//! Policy and the Places come from one function, [`permissions`], which the shell's `/resume`
//! picker reaches through a Session call, [`SessionActions::resume_picked`]. The shell's Chat
//! comes from an engine step, [`chat`], before its launch dialogs, and the assembly selects its
//! Model on it ([`Selecting`]). The shell's tool servers start in the background through the
//! Session ([`ServerStart::begin`]), and one Session step sets them on the Actions once they have
//! started ([`servers_started`]).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use super::chat::{Chat, Credential, CredentialStore, Provider};
use super::client::ClientCapabilities;
use super::driver::{self, SharedRecorder};
use super::hooks::PromptHooks;
use super::session::{Opened, Reopen};
use super::tools::bash::Timeouts;
use super::tools::mcp::Mcp;
use super::tools::mcp_clients::StartServer;
use super::tools::{web_search, Actions, Attachments, Effects, ExpandSkill, FindSkills};
use crate::domain::agent::{self, Agent};
use crate::domain::command::Catalog;
use crate::domain::context::{Context, Instruction, SystemOptions};
use crate::domain::journal::{Record, Reopened, SavedMode};
use crate::domain::orchestration::{self, Switches};
use crate::domain::permission::{Launch, Source, SourceSettings};
use crate::domain::plugin::{Inventory, Plugin};
use crate::domain::session::Entrypoint;
use crate::domain::teammate;
use crate::domain::workspace::{PrintValues, ProjectValues};

mod permissions;
mod selection;

pub use permissions::{
    permissions, policy, resumed_mode, Grants, Opening, PermissionSettings, SessionActions,
};
pub use selection::{chat, select, Combos, Refusal, Selecting, Selection};

/// Where a launch's folders are: the home directory, whether a path is a folder, and the folder
/// a Session's long tool results go to.
pub trait Folders {
    fn home(&self) -> Option<PathBuf>;
    fn is_dir(&self, path: &Path) -> bool;
    /// The folder the long tool results of Session `session` in `workspace` are saved in.
    fn tool_results(&self, workspace: &Path, session: &str) -> Option<PathBuf>;
}

/// The tool servers a launch declares, and their start.
pub trait ToolServers {
    /// Reads what installed plugins declare, with the notices about their servers.
    fn declare_plugins(&mut self) -> Vec<String>;
    /// Reads what the settings scopes declare, with the names of the project's servers in
    /// their file's order, or why they cannot be read.
    fn declare(&mut self, workspace: &Path) -> Result<Vec<String>, String>;
    /// Starts, before it returns, the servers declared and those given on the command line, of
    /// the project's only those `project` names. None when there is no server to start;
    /// otherwise the started servers and the notices of their start.
    fn start(
        &mut self,
        project: &[String],
        entrypoint: Entrypoint,
        workspace: &Path,
    ) -> Option<(Box<dyn Mcp>, Vec<String>)>;
    /// What starts the servers that the definitions of `--agents` have of their own, each when a
    /// sub-agent of its type runs.
    fn own(&self, entrypoint: Entrypoint, workspace: &Path) -> StartServer;
}

/// The hooks of a Workspace's settings files and of its plugins.
pub trait HookFiles {
    /// The hooks a Session opened by `entrypoint` runs in `workspace`, and for each settings file
    /// whose hooks an untrusted Workspace withholds, its name and how many it holds.
    fn read(
        &self,
        entrypoint: Entrypoint,
        workspace: &Path,
        trusted: bool,
        plugins: &Inventory,
    ) -> (Box<dyn PromptHooks + Send>, Vec<(&'static str, usize)>);
}

/// The user's and the project's agent files.
pub trait AgentFiles {
    fn user(&self) -> Vec<Agent>;
    fn project(&self, workspace: &Path) -> Vec<Agent>;
}

/// The instruction files and the environment a Session's requests carry.
pub trait InstructionFiles {
    /// The context of a Session labelled `label` in `workspace`, what a read attaches, and the
    /// instruction files the context holds.
    fn read(
        &self,
        label: &str,
        workspace: &Path,
        system: &SystemOptions,
        added: &[PathBuf],
        additional: &[PathBuf],
        offers_bash: bool,
    ) -> (
        Context,
        Option<Box<dyn Attachments + Send>>,
        Vec<Instruction>,
    );
}

/// The ports the assembly reaches the files and the tool servers of a launch through.
pub struct Ports<'a> {
    pub folders: &'a dyn Folders,
    pub hooks: &'a dyn HookFiles,
    pub agents: &'a dyn AgentFiles,
    pub instructions: &'a dyn InstructionFiles,
    pub tool_servers: &'a mut dyn ToolServers,
}

/// How a Session's tool servers start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// Before the assembly returns, as print mode starts them.
    Blocking,
    /// Later, in the background, as the shell starts them once its screen is open: the assembly
    /// starts none, and the client begins the start through the Session ([`ServerStart::begin`]).
    Background,
}

/// A background start of a launch's tool servers, which the engine's adapters implement: the
/// startup the client polls until the servers have started, and the guard that stops them when
/// it drops.
pub trait Background {
    type Startup;
    type Guard;
    /// Begins starting the servers in `workspace`; `None` when there is none to start.
    fn begin(self, workspace: &Path) -> Option<(Self::Startup, Self::Guard)>;
}

/// How a Session's tool servers start, as its launch asked, for a background start the client
/// begins later.
pub struct ServerStart {
    start: Start,
    workspace: PathBuf,
}

impl ServerStart {
    /// Begins the background start of `servers`, once the client has settled the reopen: the
    /// startup the client polls, and the guard it drops after the Actions, so that the servers
    /// see an orderly end of their input. `None` when the launch started its servers before the
    /// assembly returned, or when there is none to start.
    pub fn begin<B: Background>(self, servers: B) -> Option<(B::Startup, B::Guard)> {
        match self.start {
            Start::Blocking => None,
            Start::Background => servers.begin(&self.workspace),
        }
    }
}

/// The tool servers a launch asks for.
pub struct ServerInputs {
    pub start: Start,
    /// `--strict-mcp-config`: only the servers given on the command line start.
    pub strict: bool,
    /// The names of the project's servers the settings disable.
    pub disabled: Vec<String>,
}

/// Access to the Providers, as the client builds it: the Provider objects, the credential
/// store, the keys the environment gives, the Model Anthropic fetches with, and whether the
/// route is a Combo, whose credentials its selection pins.
pub struct ProviderAccess {
    pub providers: Vec<Arc<dyn Provider>>,
    pub store: Box<dyn CredentialStore>,
    /// Each key with its Provider and the variable that holds it.
    pub environment: Vec<(&'static str, &'static str, Credential)>,
    pub anthropic_fetch_model: Option<String>,
    pub combo: bool,
}

impl ProviderAccess {
    /// The Chat over this access: each environment key used without asking, and every Provider
    /// signed in unless the route is a Combo.
    fn chat(self) -> Chat {
        let mut chat = selection::chat(self.providers, self.store, self.anthropic_fetch_model);
        for (provider, variable, key) in self.environment {
            chat.use_environment(provider, variable, key);
        }
        if !self.combo {
            let _ = chat.login_all();
        }
        chat
    }
}

/// What a client gives the assembly for Provider access: how it resolves the access the
/// assembly builds the Session's Chat from, or the Chat the client signed in on, on which the
/// assembly selects the launch's Model ([`Selecting`]).
pub trait Access {
    /// The Chat the Session holds, and the launch's Model selection when the assembly makes it.
    fn chat(self) -> Result<(Chat, Option<Selection>), Failure>;
}

/// The client resolves access after blocking servers start, before the Chat is built, and
/// selects the Model itself.
impl<F: FnOnce() -> Result<ProviderAccess, Failure>> Access for F {
    fn chat(self) -> Result<(Chat, Option<Selection>), Failure> {
        Ok((self()?.chat(), None))
    }
}

/// The skills a Session offers, and how a skill is expanded and found.
pub struct Skills {
    pub catalog: Catalog,
    pub expand: ExpandSkill,
    pub find: FindSkills,
}

/// What a client launches a Session with, and its Provider access.
pub struct Inputs<'a, A = Box<dyn FnOnce() -> Result<ProviderAccess, Failure> + 'a>> {
    /// Who opens the Session. The context label and the hook reading follow from it.
    pub entrypoint: Entrypoint,
    /// The client's settings and logging functions for the Turn driver.
    pub turns: driver::Environment,
    /// The working folder.
    pub workspace: PathBuf,
    /// The folders `--add-dir` added, whose instruction files may be read too. The shell
    /// supplies the folders approved at launch.
    pub added: Vec<PathBuf>,
    /// The folders the client asked about and the user approved, added to the Places as they
    /// are, as the shell asks about `--add-dir` folders.
    pub approved: Vec<PathBuf>,
    /// The permission settings of each settings source.
    pub sources: Vec<(Source, SourceSettings)>,
    /// What the settings say of workflows.
    pub workflows: orchestration::Settings,
    /// What the settings say of showing the files a command changes.
    pub command_diffs: Option<bool>,
    /// Whether a trust record trusts the Workspace.
    pub trusted: bool,
    /// What the Workspace's project settings file sets.
    pub project_values: ProjectValues,
    pub web_search: web_search::Service,
    /// The permission mode and the rules given on the command line.
    pub permissions: Launch,
    /// The kind of reopen the command line asks for.
    pub reopen: &'a Reopen,
    /// The saved mode of the journal the client reopened, which the shell's mode follows.
    pub saved_mode: Option<SavedMode>,
    pub system: SystemOptions,
    /// The plugins the launch loaded.
    pub plugins: &'a Inventory,
    /// The turn limit of a sub-agent.
    pub agent_turns: Option<usize>,
    /// The agent definitions and the main agent the launch gives.
    pub agents: LaunchAgents,
    /// The Model and effort defaults for sub-agents of this Session.
    pub subagent_defaults: super::tools::agent::Defaults,
    /// Whether the outputs the Session saves are removed when the process exits.
    pub discard_outputs: bool,
    pub skills: Option<Skills>,
    /// The process environment.
    pub environment: &'a dyn Fn(&str) -> Option<String>,
    pub tool_servers: ServerInputs,
    /// How the Session's Chat comes from Provider access ([`Access`]).
    pub provider_access: A,
    /// The journal the client has already opened, as print mode opens it for `-c` and
    /// `--resume`.
    pub journal: Option<Opened>,
}

/// The agent types `--agents` defines and the agent the main conversation runs as
/// (fixtures/background/agent-options-print.json).
#[derive(Debug, Default)]
pub struct LaunchAgents {
    /// The definitions, which replace an agent file's agent or a built-in type of their name
    /// (clash-file, clash-builtin).
    pub definitions: Vec<Agent>,
    pub main: Option<MainAgent>,
    /// The teammate this process is, when it was launched alone with agent teams on (F12 R63).
    pub alone: Option<super::tools::team::Alone>,
    /// Where a teammate that a named call starts is to run, in the shell (F12 R62).
    pub teammate_mode: teammate::Mode,
}

/// Who names the agent the main conversation runs as: `--agent`, whose unknown name ends the
/// launch, or the `agent` setting, whose unknown name is ignored (agent-unknown, set-unknown), or
/// the agent type of a teammate launched alone, whose unknown name leaves the setting's in force
/// (chunk-8wnzpmd9.js, read from source).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MainAgent {
    Option(String),
    Setting(String),
    Teammate {
        agent_type: String,
        setting: Option<String>,
    },
}

/// What a Session assembly withheld, for the client to word.
#[derive(Debug, PartialEq, Eq)]
pub enum Notice {
    /// What an untrusted Workspace's settings set that is ignored: the project file's values and
    /// the local file's grants.
    Untrusted {
        values: PrintValues,
        ignored_local: Option<SourceSettings>,
    },
    /// The hooks of the settings file `file`, `count` of them, that an untrusted Workspace
    /// withholds.
    WithheldHooks { file: &'static str, count: usize },
    /// The plugins whose hooks and servers an untrusted Workspace withholds.
    WithheldPlugins(Vec<Plugin>),
    /// The project's servers, `count` of them, that an untrusted Workspace withholds.
    WithheldProjectServers { count: usize },
    /// What the tool servers' adapter says of a server it could not read or start, in its words.
    ToolServer(String),
    /// Why an observer that an agent type declares is not started, in full.
    Observer(String),
}

/// Why a Session could not be opened: the message a client reports and its exit code.
#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub code: u8,
}

/// An opened Session: its Actions behind one lock, with the Policy, the Places, the tool
/// servers, the agents and the instruction context set on them, the context and the instruction
/// files it holds, the hooks it runs, its Chat with the launch's Model selection when the
/// assembly made it, and its journal, whose Recorder is behind a lock of its own, once one is
/// given or bound.
pub struct Session<E: Effects> {
    /// Submits prompts to the owner thread started when this Session opened.
    pub turns: driver::Handle<E>,
    pub actions: Arc<Mutex<Actions<E>>>,
    pub context: Context,
    /// The instruction files the context holds.
    pub instructions: Vec<Instruction>,
    pub hooks: Box<dyn PromptHooks + Send>,
    pub chat: Chat,
    /// What the assembly's selection made of the launch's Model options; `None` when the client
    /// selects the Model itself, as print mode does.
    pub selection: Option<Selection>,
    /// How its tool servers start, for a background start ([`ServerStart::begin`]).
    pub tool_servers: ServerStart,
    pub journal: Option<Arc<Journal>>,
}

/// Where to save long command output: beside the journal, even if that is another project's. Print
/// can run without a persistent journal and saves it for the Workspace then.
pub enum CommandOutput<'a> {
    Workspace(&'a str, &'a dyn Folders),
    Journal(Option<&'a str>),
}

/// Bind after any Transfer dialog. Binary tool results always follow the recorder. Long command
/// output can also be saved for a transient Session, using the Workspace and its Session ID.
pub fn bind_recorder<E: Effects>(
    journal: &SharedRecorder,
    chat: &Chat,
    persist: bool,
    recipient: Option<&str>,
    turns: &mut driver::Handle<E>,
    output: CommandOutput<'_>,
) {
    let mut recorder = journal.lock().unwrap_or_else(PoisonError::into_inner);
    recorder.protect(chat.credential_mask());
    if persist {
        recorder.bind_recipient(recipient);
    }
    turns.journal = Some(journal.clone());
    if let Some(actions) = &turns.actions {
        let mut actions = actions.lock().unwrap_or_else(PoisonError::into_inner);
        // A Session that starts in a worktree says so in its journal. A folder that could not be
        // verified leaves what the journal says of it, for the next resume. One that cannot be
        // written fails the first Turn's record too.
        if let Some(stay) = actions.stay() {
            let _ = recorder.worktree(Some(&stay));
        }
        let results = recorder.tool_results();
        let (id, folder) = match output {
            CommandOutput::Workspace(id, folders) => {
                let places = actions.places();
                let workspace = || folders.tool_results(places.root()?, id);
                (Some(id), results.clone().or_else(workspace))
            }
            CommandOutput::Journal(id) => (id, results.clone()),
        };
        if let Some((id, folder)) = id.zip(folder) {
            actions.set_session(id, folder);
        }
        actions.keep_tool_results_in(results);
    }
}

impl<E: Effects> Session<E> {
    /// Binds the journal recorder: to `journal`, the one the client opened, or else to the one
    /// the Session already holds. The recorder masks the Chat's credentials, binds `recipient`
    /// when the launch `persist`s, and the Actions keep their tool results in the Session's
    /// folders. None when there is no journal.
    pub fn bind_recorder(
        &mut self,
        journal: Option<Opened>,
        persist: bool,
        recipient: Option<&str>,
        folders: &dyn Folders,
    ) -> Option<Arc<Journal>> {
        if let Some(journal) = journal {
            self.journal = Some(Arc::new(Journal::from(journal)));
        }
        let journal = self.journal.clone()?;
        bind_recorder(
            &journal.recorder,
            &self.chat,
            persist,
            recipient,
            &mut self.turns,
            CommandOutput::Workspace(&journal.id, folders),
        );
        Some(journal)
    }

    /// Replaces the Session's Chat with one over `access`, for a recorded route that is no
    /// longer available. No tool server starts again.
    pub fn replace_chat(&mut self, access: ProviderAccess) {
        self.chat = access.chat();
    }
}

/// A Session's journal as the assembly holds it once a client opened it: its ID, what it
/// reopened, and its Recorder, which the client and the Turn driver share, each taking the lock
/// for one record at a time.
pub struct Journal {
    pub id: String,
    pub reopened: Reopened,
    pub recorder: SharedRecorder,
}

impl From<Opened> for Journal {
    fn from(opened: Opened) -> Self {
        Journal {
            id: opened.id,
            reopened: opened.reopened,
            recorder: Arc::new(Mutex::new(opened.recorder)),
        }
    }
}

/// An opened Session and the notices its opening produced.
pub type Assembled<E> = (Session<E>, Vec<Notice>);

/// Opens a Session for a client that declared `capabilities`, with `effects`, from `inputs`,
/// and gives the notices it produced in the order a client shows them.
pub fn open<E: Effects + Send + 'static, A: Access>(
    inputs: Inputs<'_, A>,
    capabilities: ClientCapabilities,
    effects: E,
    ports: &mut Ports<'_>,
) -> Result<Assembled<E>, Failure> {
    let Inputs {
        entrypoint,
        turns,
        workspace,
        added,
        approved,
        sources,
        trusted,
        project_values,
        web_search,
        permissions,
        reopen,
        saved_mode,
        system,
        plugins,
        agent_turns,
        agents: launch_agents,
        subagent_defaults,
        discard_outputs,
        skills,
        environment,
        tool_servers,
        provider_access,
        journal,
        workflows,
        command_diffs,
    } = inputs;
    let mut notices = Vec::new();
    let ignored_local = sources
        .iter()
        .find(|(source, _)| *source == Source::Local)
        .map(|(_, settings)| settings)
        .filter(|settings| !settings.allow.is_empty() || !settings.directories.is_empty())
        .filter(|_| !permissions.accepts_grants(Source::Local, trusted))
        .cloned();
    let values = project_values.in_print_mode(trusted);
    let ignored = values.ignored_allow_rules > 0
        || values.ignored_additional_directories > 0
        || !values.withheld_env.is_empty();
    if ignored || ignored_local.is_some() {
        notices.push(Notice::Untrusted {
            values,
            ignored_local,
        });
    }
    let (hooks, withheld) = ports.hooks.read(entrypoint, &workspace, trusted, plugins);
    notices
        .extend((withheld.into_iter()).map(|(file, count)| Notice::WithheldHooks { file, count }));
    if !trusted {
        let withheld: Vec<Plugin> = (plugins.plugins.iter())
            .filter(|plugin| plugin.withheld())
            .cloned()
            .collect();
        if !withheld.is_empty() {
            notices.push(Notice::WithheldPlugins(withheld));
        }
    }
    let grants = Grants {
        entrypoint,
        workspace: &workspace,
        launch: &permissions,
        approved: &approved,
        trusted,
    };
    let mut actions = actions(
        &grants,
        &sources,
        saved_mode,
        Opening::Launch(entrypoint, reopen),
        discard_outputs,
        effects,
        ports.folders,
        environment,
    )
    .with_web_search(web_search)
    .with_command_diffs(command_diffs, environment)
    .for_client(capabilities, entrypoint);
    if !tool_servers.strict {
        notices.extend(
            ports
                .tool_servers
                .declare_plugins()
                .into_iter()
                .map(Notice::ToolServer),
        );
    }
    if tool_servers.start == Start::Blocking {
        let declared = match tool_servers.strict {
            true => None,
            false => Some(ports.tool_servers.declare(&workspace)),
        };
        let mut project = Vec::new();
        if let Some(declared) = declared {
            match declared {
                Ok(mut names) if trusted => {
                    names.retain(|name| !tool_servers.disabled.contains(name));
                    project = names;
                }
                Ok(names) if !names.is_empty() => {
                    notices.push(Notice::WithheldProjectServers { count: names.len() });
                }
                Ok(_) => {}
                Err(message) => notices.push(Notice::ToolServer(message)),
            }
        }
        if let Some((client, started)) =
            (ports.tool_servers).start(&project, entrypoint, &workspace)
        {
            notices.extend(started.into_iter().map(Notice::ToolServer));
            actions.set_boxed_mcp(client);
        }
    }
    if let Some(skills) = skills {
        let mut catalog = skills.catalog;
        // With the Cron tools off there is no /loop (fixtures/background/loop-print.json,
        // loop-cron-off).
        if crate::application::tools::judged(&actions.judgement()).cron_disabled() {
            catalog = catalog.without(crate::domain::looping::NAME);
        }
        actions = actions.with_skills(catalog, skills.expand, skills.find);
    }
    let offers_bash = actions.offered().iter().any(|tool| tool.name == "Bash");
    let label = match entrypoint {
        Entrypoint::Print => "print",
        Entrypoint::Shell => "interactive",
    };
    let (context, attachments, instructions) = ports.instructions.read(
        label,
        &workspace,
        &system,
        &added,
        actions.places().additional(),
        offers_bash,
    );
    if let Some(attachments) = attachments {
        actions.attach_with(attachments);
    }
    actions.set_plugins(plugins.roots());
    let agents = agents(
        ports.agents,
        &workspace,
        plugins.agents(),
        launch_agents.definitions,
    );
    // RYUZI_DISABLE_EXPLORE_PLAN_AGENTS, RYUZI_AGENT_SDK_DISABLE_BUILTIN_AGENTS and
    // RYUZI_FORK_SUBAGENT: the comparator's CLAUDE_CODE_DISABLE_EXPLORE_PLAN_AGENTS,
    // CLAUDE_AGENT_SDK_DISABLE_BUILTIN_AGENTS and CLAUDE_CODE_FORK_SUBAGENT (ADR 0004).
    let mut switches = super::tools::agent::Switches::from_env(environment);
    // RYUZI_COORDINATOR_MODE and the variables beside it: the comparator's
    // CLAUDE_CODE_COORDINATOR_ variables of those names (ADR 0004).
    let coordinator = super::tools::coordinator::Coordinator::from_env(environment, entrypoint);
    switches.coordinator = coordinator.is_some();
    actions.enable_agents_with(&context, agents, agent_turns, switches);
    notices.extend(
        actions
            .refused_observers()
            .into_iter()
            .map(Notice::Observer),
    );
    // RYUZI_SUBAGENT_MODEL, RYUZI_SUBAGENT_MODEL_FORCE, RYUZI_SUBAGENT_EFFORT and
    // RYUZI_WORKFLOW_SUBAGENT_MODEL: the comparator's CLAUDE_CODE_ variables of those names (ADR
    // 0004).
    actions.start_servers_with(ports.tool_servers.own(entrypoint, &workspace));
    actions.set_subagent_defaults(subagent_defaults);
    // RYUZI_DISABLE_WORKFLOWS, RYUZI_WORKFLOWS and the RYUZI_WORKFLOW_SIZE_WARNING_ variables:
    // the comparator's CLAUDE_CODE_ variables of those names (ADR 0004).
    let switches = Switches::new(workflows, environment);
    actions.set_orchestration(switches);
    // RYUZI_MAX_SUBAGENT_SPAWN_DEPTH, RYUZI_MAX_CONCURRENT_SUBAGENTS and
    // RYUZI_ASYNC_AGENT_STALL_TIMEOUT_MS: the comparator's CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH,
    // CLAUDE_CODE_MAX_CONCURRENT_SUBAGENTS and CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS (ADR 0004).
    actions.set_subagent_limits(super::tools::agent::Limits::from_env(environment));
    let mut context = context;
    if let Some(mode) = coordinator {
        actions.enter_coordinator(mode, &mut context);
    }
    match &launch_agents.main {
        Some(MainAgent::Option(name)) => (actions.run_as(&mut context, name, &system))
            .map_err(|message| Failure { message, code: 1 })?,
        Some(MainAgent::Setting(name)) => {
            let _ = actions.run_as(&mut context, name, &system);
        }
        Some(MainAgent::Teammate {
            agent_type,
            setting,
        }) => {
            let typed = actions.run_as(&mut context, agent_type, &system);
            if let (Err(_), Some(name)) = (typed, setting) {
                let _ = actions.run_as(&mut context, name, &system);
            }
        }
        None => {}
    }
    actions.set_teammate_mode(launch_agents.teammate_mode);
    if let Some(alone) = launch_agents.alone {
        actions.join_alone(&mut context, alone);
    }
    let (chat, selection) = provider_access.chat()?;
    let tool_servers = ServerStart {
        start: tool_servers.start,
        workspace,
    };
    let actions = Arc::new(Mutex::new(actions));
    let mut turns = driver::Handle::new(turns);
    turns.actions = Some(actions.clone());
    turns.orchestrate(switches);
    let session = Session {
        turns,
        actions,
        context,
        instructions,
        hooks,
        chat,
        selection,
        tool_servers,
        journal: journal.map(|journal| Arc::new(Journal::from(journal))),
    };
    Ok((session, notices))
}

/// The agents the Agent tool can start besides the built-in types, as their `files` are now: the
/// user's and the `plugins`', hidden by the project's of the same name in `workspace`, which a
/// definition of `--agents` replaces.
pub fn agents(
    files: &dyn AgentFiles,
    workspace: &Path,
    plugins: Vec<Agent>,
    definitions: Vec<Agent>,
) -> Vec<Agent> {
    let mut user = files.user();
    user.extend(plugins);
    // merged keeps the second list's agent of a name both lists have.
    agent::merged(agent::merged(user, files.project(workspace)), definitions)
}

/// Name the remote servers while their background startup is in progress.
pub fn servers_starting<E: Effects>(actions: &mut Actions<E>, names: Vec<String>) {
    super::tools::judged(&actions.judgement()).mcp_pending = names;
}

/// The Session step once a background start of its tool servers has completed: sets the started
/// `client` on the Session's `actions`, restores the tools of the reopened `records` when there
/// are any, and gives back the `notices` of the start, which the client shows.
pub fn servers_started<E: Effects>(
    actions: &mut Actions<E>,
    client: impl Mcp + 'static,
    notices: Vec<String>,
    records: &[Record],
) -> Vec<String> {
    actions.set_mcp(client);
    if !records.is_empty() {
        actions.restore_tools(records);
    }
    notices
}

/// The Actions of a launch: the Policy and the Places [`permissions`] builds for `grants` over the
/// settings `sources`, with `saved`, the reopened journal's saved mode, as the Session `opening`
/// takes it, judged against the workspace, the folders `--add-dir` and the settings add, and the
/// home directory, with `effects` and the timeouts and tool search the `environment` sets.
#[allow(clippy::too_many_arguments)]
pub fn actions<E: Effects>(
    grants: &Grants<'_>,
    sources: &[(Source, SourceSettings)],
    saved: Option<SavedMode>,
    opening: Opening<'_>,
    discard_outputs: bool,
    mut effects: E,
    folders: &dyn Folders,
    environment: &dyn Fn(&str) -> Option<String>,
) -> Actions<E> {
    let sources: Vec<(Source, &SourceSettings)> = sources
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let mut launch = grants.launch.clone();
    launch.settle_proactivity(environment);
    let grants = Grants {
        launch: &launch,
        ..*grants
    };
    let (policy, places) = permissions(&grants, &sources, saved, opening, folders);
    if discard_outputs {
        effects.discard_outputs_on_exit();
    }
    Actions::new(policy, places, effects)
        .with_tool_search(environment)
        .with_cron(environment)
        .with_proactivity(launch.proactivity)
        .with_question_previews(environment)
        .with_timeouts(Timeouts::from_env(environment))
        // RYUZI_AUTO_BACKGROUND_TASKS, RYUZI_MCP_AUTO_BACKGROUND_MS and
        // RYUZI_DISABLE_BACKGROUND_TASKS: the comparator's CLAUDE_AUTO_BACKGROUND_TASKS,
        // CLAUDE_CODE_MCP_AUTO_BACKGROUND_MS and CLAUDE_CODE_DISABLE_BACKGROUND_TASKS (ADR 0004).
        .with_mcp_move(super::tools::mcp_task::auto_background(environment))
        // The shell moves without the automatic switch, and RYUZI_DISABLE_MCP_TASKS and
        // RYUZI_DISABLE_MCP_TASK_BACKGROUND say what a server's Task of a call may do.
        .with_shell_mcp(super::tools::mcp_task::shell_move(environment))
        .with_result_limits(super::tools::mcp_result::Limits::read(environment))
}

#[cfg(test)]
mod tests;
