//! Session assembly (ADR 0063): one function opens a Session for any client from its launch
//! inputs and the answers it declared it can give. It builds the Places and the Policy, the
//! Actions, the hooks, the agents and the instruction context, and returns the notices a client
//! shows about what it withheld, as values the client words. Settings, hooks, agent files and
//! instruction files are reached through the ports below, which the engine's adapters implement.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::client::ClientCapabilities;
use super::hooks::PromptHooks;
use super::tools::bash::Timeouts;
use super::tools::{web_search, Actions, Attachments, Effects, ExpandSkill, FindSkills};
use crate::domain::agent::{self, Agent};
use crate::domain::command::Catalog;
use crate::domain::context::{Context, SystemOptions};
use crate::domain::permission::{Launch, Places, Policy, Source, SourceSettings};
use crate::domain::plugin::{Inventory, Plugin};
use crate::domain::session::Entrypoint;
use crate::domain::workspace::{PrintValues, ProjectValues};

/// Where a launch's folders are: the home directory, and whether a path is a folder.
pub trait Folders {
    fn home(&self) -> Option<PathBuf>;
    fn is_dir(&self, path: &Path) -> bool;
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

/// The ports the assembly reaches the files of a launch through.
pub struct Ports<'a> {
    pub folders: &'a dyn Folders,
    pub hooks: &'a dyn HookFiles,
    pub agents: &'a dyn AgentFiles,
    pub instructions: &'a dyn InstructionFiles,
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
}

/// Why a Session could not be opened: the message a client reports and its exit code.
#[derive(Debug, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub code: u8,
}

/// An opened Session: its Actions behind one lock, with the Policy, the Places, the agents and
/// the instruction context set on them, the context, and the hooks it runs.
pub struct Session<E: Effects> {
    pub actions: Arc<Mutex<Actions<E>>>,
    pub context: Context,
    pub hooks: Box<dyn PromptHooks>,
}

/// Opens a Session for a client that declared `capabilities`, with `effects`, from `inputs`,
/// and gives the notices it produced in the order a client shows them.
pub fn open<E: Effects>(
    inputs: Inputs<'_>,
    capabilities: ClientCapabilities,
    effects: E,
    ports: &Ports<'_>,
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
