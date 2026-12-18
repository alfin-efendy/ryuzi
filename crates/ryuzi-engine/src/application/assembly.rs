//! Session assembly (ADR 0063): one function opens a Session for any client from its launch
//! inputs and the answers it declared it can give. It builds the Places and the Policy, the
//! Actions, the hooks, the tool servers, the agents, the instruction context and the Chat, and
//! returns the notices a client shows about what it withheld, as values the client words.
//! Settings, hooks, tool servers, agent files and instruction files are reached through the ports
//! below, which the engine's adapters implement. Two Session steps follow the opening: binding the
//! journal recorder, and replacing the Chat for a recorded route that is no longer available.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use super::chat::{Chat, Credential, CredentialStore, Provider};
use super::client::ClientCapabilities;
use super::hooks::PromptHooks;
use super::session::Opened;
use super::tools::bash::Timeouts;
use super::tools::mcp::Mcp;
use super::tools::{web_search, Actions, Attachments, Effects, ExpandSkill, FindSkills};
use crate::domain::agent::{self, Agent};
use crate::domain::command::Catalog;
use crate::domain::context::{Context, SystemOptions};
use crate::domain::permission::{Launch, Places, Policy, Source, SourceSettings};
use crate::domain::plugin::{Inventory, Plugin};
use crate::domain::session::Entrypoint;
use crate::domain::workspace::{PrintValues, ProjectValues};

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
    /// Reads what the settings scopes declare and, with `plugins`, what installed plugins
    /// declare, with the notices about the plugins' servers.
    fn declare(&mut self, workspace: &Path, plugins: bool) -> Declared;
    /// Starts, before it returns, the servers declared and those given on the command line, of
    /// the project's only those `project` names. None when there is no server to start;
    /// otherwise the started servers and the notices of their start.
    fn start(
        &mut self,
        project: &[String],
        entrypoint: Entrypoint,
        workspace: &Path,
    ) -> Option<(Box<dyn Mcp>, Vec<String>)>;
}

/// What [`ToolServers::declare`] read.
pub struct Declared {
    /// The notices about the servers of installed plugins.
    pub notices: Vec<String>,
    /// The names of the project's servers, in their file's order, or why they cannot be read.
    pub project: Result<Vec<String>, String>,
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
    ) -> (Box<dyn PromptHooks>, Vec<(&'static str, usize)>);
}

/// The user's and the project's agent files.
pub trait AgentFiles {
    fn user(&self) -> Vec<Agent>;
    fn project(&self, workspace: &Path) -> Vec<Agent>;
}

/// The instruction files and the environment a Session's requests carry.
pub trait InstructionFiles {
    /// The context of a Session labelled `label` in `workspace`, and what a read attaches.
    fn read(
        &self,
        label: &str,
        workspace: &Path,
        system: &SystemOptions,
        added: &[PathBuf],
        additional: &[PathBuf],
        offers_bash: bool,
    ) -> (Context, Option<Box<dyn Attachments + Send>>);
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
    /// Later, by the client, as the shell starts them once its screen is open: the assembly
    /// starts none.
    Background,
}

/// The tool servers a launch asks for.
pub struct ServerInputs {
    pub start: Start,
    /// Whether the servers of installed plugins start.
    pub plugins: bool,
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
        let mut chat = Chat::new(self.providers, self.store)
            .with_anthropic_fetch_model(self.anthropic_fetch_model);
        for (provider, variable, key) in self.environment {
            chat.use_environment(provider, variable, key);
        }
        if !self.combo {
            let _ = chat.login_all();
        }
        chat
    }
}

/// The skills a Session offers, and how a skill is expanded and found.
pub struct Skills {
    pub catalog: Catalog,
    pub expand: ExpandSkill,
    pub find: FindSkills,
}

/// What a client launches a Session with.
pub struct Inputs<'a> {
    /// Who opens the Session. The context label and the hook reading follow from it.
    pub entrypoint: Entrypoint,
    /// The working folder.
    pub workspace: PathBuf,
    /// The folders `--add-dir` added, whose instruction files may be read too.
    pub added: Vec<PathBuf>,
    /// The permission settings of each settings source.
    pub sources: Vec<(Source, SourceSettings)>,
    /// Whether a trust record trusts the Workspace.
    pub trusted: bool,
    /// What the Workspace's project settings file sets.
    pub project_values: ProjectValues,
    pub web_search: web_search::Service,
    /// The permission mode and the rules given on the command line.
    pub permissions: Launch,
    pub system: SystemOptions,
    /// The plugins the launch loaded.
    pub plugins: &'a Inventory,
    /// Whether the agents of installed plugins are offered.
    pub plugin_agents: bool,
    /// The turn limit of a sub-agent.
    pub agent_turns: Option<usize>,
    /// Whether the outputs the Session saves are removed when the process exits.
    pub discard_outputs: bool,
    pub skills: Option<Skills>,
    /// The process environment.
    pub environment: &'a dyn Fn(&str) -> Option<String>,
    pub tool_servers: ServerInputs,
    /// The client resolves access after blocking servers start, before the Chat is built.
    pub provider_access: Box<dyn FnOnce() -> Result<ProviderAccess, Failure> + 'a>,
    /// The journal the client has already opened, as print mode opens it for `-c` and
    /// `--resume`.
    pub journal: Option<Opened>,
    /// Whether the tokens of saved tool-server results are counted.
    pub count_saved_results: bool,
    /// Whether a prompt's record carries the permission mode.
    pub record_prompt_mode: bool,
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
}

/// Why a Session could not be opened: the message a client reports and its exit code.
#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub code: u8,
}

/// An opened Session: its Actions behind one lock, with the Policy, the Places, the tool
/// servers, the agents and the instruction context set on them, the context, the hooks it runs,
/// its Chat, and its journal behind a lock of its own once one is given or bound.
pub struct Session<E: Effects> {
    pub actions: Arc<Mutex<Actions<E>>>,
    pub context: Context,
    pub hooks: Box<dyn PromptHooks>,
    pub chat: Chat,
    pub journal: Option<Arc<Mutex<Opened>>>,
    /// Whether the Turn driver counts the tokens of saved tool-server results.
    pub count_saved_results: bool,
    /// Whether the Turn driver records the permission mode with each prompt.
    pub record_prompt_mode: bool,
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
    ) -> Option<Arc<Mutex<Opened>>> {
        if let Some(journal) = journal {
            self.journal = Some(Arc::new(Mutex::new(journal)));
        }
        let shared = self.journal.clone()?;
        let mut journal = shared.lock().unwrap_or_else(PoisonError::into_inner);
        journal.recorder.protect(self.chat.credential_mask());
        if persist {
            journal.recorder.bind_recipient(recipient);
        }
        let mut actions = self.actions.lock().unwrap_or_else(PoisonError::into_inner);
        actions.keep_tool_results_in(journal.recorder.tool_results());
        let root = actions.places().root().map(Path::to_path_buf);
        if let Some(results) = root.and_then(|root| folders.tool_results(&root, &journal.id)) {
            actions.set_session(&journal.id, results);
        }
        drop(actions);
        drop(journal);
        Some(shared)
    }

    /// Replaces the Session's Chat with one over `access`, for a recorded route that is no
    /// longer available. No tool server starts again.
    pub fn replace_chat(&mut self, access: ProviderAccess) {
        self.chat = access.chat();
    }
}

/// Opens a Session for a client that declared `capabilities`, with `effects`, from `inputs`,
/// and gives the notices it produced in the order a client shows them.
pub fn open<E: Effects>(
    inputs: Inputs<'_>,
    capabilities: ClientCapabilities,
    effects: E,
    ports: &mut Ports<'_>,
) -> Result<(Session<E>, Vec<Notice>), Failure> {
    let Inputs {
        entrypoint,
        workspace,
        added,
        sources,
        trusted,
        project_values,
        web_search,
        permissions,
        system,
        plugins,
        plugin_agents,
        agent_turns,
        discard_outputs,
        skills,
        environment,
        tool_servers,
        provider_access,
        journal,
        count_saved_results,
        record_prompt_mode,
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
    let mut actions = actions(
        &workspace,
        &permissions,
        trusted,
        &sources,
        discard_outputs,
        effects,
        ports.folders,
        environment,
    )
    .with_web_search(web_search)
    .for_client(capabilities, entrypoint);
    if tool_servers.start == Start::Blocking {
        let declared = match tool_servers.strict {
            true => None,
            false => Some(ports.tool_servers.declare(&workspace, tool_servers.plugins)),
        };
        let mut project = Vec::new();
        if let Some(declared) = declared {
            notices.extend(declared.notices.into_iter().map(Notice::ToolServer));
            match declared.project {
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
        actions = actions.with_skills(skills.catalog, skills.expand, skills.find);
    }
    let offers_bash = actions.offered().iter().any(|tool| tool.name == "Bash");
    let label = match entrypoint {
        Entrypoint::Print => "print",
        Entrypoint::Shell => "interactive",
    };
    let (context, attachments) = ports.instructions.read(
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
    let mut user = ports.agents.user();
    if plugin_agents {
        user.extend(plugins.agents());
    }
    let agents = agent::merged(user, ports.agents.project(&workspace));
    actions.enable_agents(&context, agents, agent_turns);
    let session = Session {
        actions: Arc::new(Mutex::new(actions)),
        context,
        hooks,
        chat: provider_access()?.chat(),
        journal: journal.map(|journal| Arc::new(Mutex::new(journal))),
        count_saved_results,
        record_prompt_mode,
    };
    Ok((session, notices))
}

/// The Actions of a launch in `workspace`: the command line's `permissions` over the settings
/// `sources`, judged against the workspace, the folders `--add-dir` and the settings add, and the
/// home directory, with `effects` and the timeouts and tool search the `environment` sets.
#[allow(clippy::too_many_arguments)]
pub fn actions<E: Effects>(
    workspace: &Path,
    permissions: &Launch,
    trusted: bool,
    sources: &[(Source, SourceSettings)],
    discard_outputs: bool,
    mut effects: E,
    folders: &dyn Folders,
    environment: &dyn Fn(&str) -> Option<String>,
) -> Actions<E> {
    let sources: Vec<(Source, &SourceSettings)> = sources
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let places = Places::of_launch(
        workspace.to_path_buf(),
        folders.home(),
        permissions,
        &sources,
        trusted,
        |path| folders.is_dir(path),
    );
    if discard_outputs {
        effects.discard_outputs_on_exit();
    }
    Actions::new(Policy::new(permissions, &sources, trusted), places, effects)
        .with_tool_search(environment)
        .with_timeouts(Timeouts::from_env(environment))
}

#[cfg(test)]
mod tests;
