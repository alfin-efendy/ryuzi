//! The files a Session assembly reads, on disk: the home directory and the folders of a launch,
//! the hooks of the settings files and plugins, the agent files, the instruction files and the
//! permission settings; and the tool servers it starts.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value};

use super::mcp::{self, Dynamic};
use super::{agents, hooks, instructions, journal, peers, plugins, profile, safe_mode, settings};
use crate::application::assembly::{
    AgentFiles, Background, Folders, HookFiles, InstructionFiles, PermissionSettings, Ports,
    ToolServers,
};
use crate::application::hooks::PromptHooks;
use crate::application::tools::mcp::Mcp;
use crate::application::tools::mcp_clients::StartServer;
use crate::application::tools::{web_search, Attachments};
use crate::domain::agent::Agent;
use crate::domain::context::{Context, Instruction, SystemOptions};
use crate::domain::permission::{Source, SourceSettings};
use crate::domain::plugin::{Inventory, Plugin};
use crate::domain::session::Entrypoint;

/// The machine's files.
pub struct Disk;

impl Disk {
    /// The ports of an assembly that reads the machine's files and starts `tool_servers`.
    pub fn ports<'a>(&'a self, tool_servers: &'a mut dyn ToolServers) -> Ports<'a> {
        Ports {
            folders: self,
            hooks: self,
            agents: self,
            instructions: self,
            tool_servers,
        }
    }
}

impl Folders for Disk {
    fn home(&self) -> Option<PathBuf> {
        profile::home_dir()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn tool_results(&self, workspace: &Path, session: &str) -> Option<PathBuf> {
        let data = profile::data_dir()?;
        Some(journal::tool_results(&data, workspace, session))
    }
}

/// The tool servers of a launch: those `--mcp-config` gives, those the user's, the project's and
/// the local scopes declare, and those of the installed `plugins`. In safe mode it has none.
pub struct Servers<'a> {
    given: Vec<(String, Dynamic)>,
    plugins: &'a Inventory,
    declared: Vec<(&'a Plugin, Map<String, Value>)>,
    saved: peers::Saved,
    project: Map<String, Value>,
}

impl<'a> Servers<'a> {
    pub fn new(mut given: Vec<(String, Dynamic)>, plugins: &'a Inventory) -> Servers<'a> {
        if safe_mode::on() {
            given.clear();
        }
        Servers {
            given,
            plugins,
            declared: Vec::new(),
            saved: peers::Saved::default(),
            project: Map::new(),
        }
    }

    /// Adds the plugins' declared stdio servers after the shell's other launch servers.
    pub fn background(self, mut servers: Vec<mcp::StartupServer>) -> Vec<mcp::StartupServer> {
        servers.extend(mcp::Startup::plugin_servers(self.declared));
        servers
    }
}

impl ToolServers for Servers<'_> {
    fn declare_plugins(&mut self) -> Vec<String> {
        let mut notices = Vec::new();
        self.declared = plugins::mcp_servers(self.plugins, &mut notices);
        notices
    }

    fn declare(&mut self, workspace: &Path) -> Result<Vec<String>, String> {
        // The servers the user saved outside the Workspace's files start in an untrusted
        // Workspace too (ADR 0052), and the settings that name `.mcp.json` servers do not
        // concern them.
        self.saved = peers::saved(workspace);
        if safe_mode::on() {
            return Ok(Vec::new());
        }
        mcp::project_servers(workspace).map(|entries| {
            let names = entries.keys().cloned().collect();
            self.project = entries;
            names
        })
    }

    fn start(
        &mut self,
        project: &[String],
        entrypoint: Entrypoint,
        workspace: &Path,
    ) -> Option<(Box<dyn Mcp>, Vec<String>)> {
        let mut entries = std::mem::take(&mut self.project);
        entries.retain(|name, _| project.contains(name));
        let saved = std::mem::take(&mut self.saved);
        let scopes = mcp::Scopes {
            user: saved.user,
            project: entries,
            local: saved.local,
        };
        if scopes.is_empty() && self.given.is_empty() && self.declared.is_empty() {
            return None;
        }
        let mut notices = Vec::new();
        let client = mcp::Client::start(
            scopes,
            std::mem::take(&mut self.given),
            std::mem::take(&mut self.declared),
            workspace,
            entrypoint.name(),
            &mut notices,
        );
        Some((Box::new(client), notices))
    }

    fn own(&self, entrypoint: Entrypoint, workspace: &Path) -> StartServer {
        let workspace = workspace.to_owned();
        Arc::new(move |name, entry| {
            let client = mcp::Client::own(name, entry, &workspace, entrypoint.name())?;
            Some(Box::new(client))
        })
    }
}

/// The tool servers an interactive launch starts in the background once its screen is open, as
/// `mcp::Startup::shell_servers` chooses them.
impl Background for Vec<mcp::StartupServer> {
    type Startup = mcp::Startup;
    type Guard = mcp::Shutdown;

    fn begin(self, workspace: &Path) -> Option<(mcp::Startup, mcp::Shutdown)> {
        (!self.is_empty()).then(|| mcp::Startup::begin(self, workspace))
    }
}

impl HookFiles for Disk {
    fn read(
        &self,
        entrypoint: Entrypoint,
        workspace: &Path,
        trusted: bool,
        plugins: &Inventory,
    ) -> (Box<dyn PromptHooks + Send>, Vec<(&'static str, usize)>) {
        match entrypoint {
            Entrypoint::Print => {
                let (commands, withheld) = hooks::Commands::for_print(workspace, trusted, plugins);
                (Box::new(commands), withheld)
            }
            Entrypoint::Shell => (
                Box::new(hooks::Commands::for_shell(workspace, trusted, plugins)),
                Vec::new(),
            ),
        }
    }
}

impl AgentFiles for Disk {
    fn user(&self) -> Vec<Agent> {
        agents::user()
    }

    fn project(&self, workspace: &Path) -> Vec<Agent> {
        agents::project(workspace)
    }
}

/// The agent files of a Workspace the person trusted, from the folders its project had then: a
/// repository that appears above it later adds none that nobody was asked about.
pub struct TrustedAgents(Vec<PathBuf>);

impl TrustedAgents {
    pub fn of(workspace: &Path) -> TrustedAgents {
        TrustedAgents(agents::project_folders(workspace))
    }
}

impl AgentFiles for TrustedAgents {
    fn user(&self) -> Vec<Agent> {
        agents::user()
    }

    fn project(&self, _workspace: &Path) -> Vec<Agent> {
        agents::in_folders(&self.0)
    }
}

impl InstructionFiles for Disk {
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
    ) {
        let (context, attachments, sources) =
            instructions::session(label, workspace, system, added, additional, offers_bash);
        let attachments = attachments.map(|read| Box::new(read) as Box<dyn Attachments + Send>);
        (context, attachments, sources)
    }
}

impl PermissionSettings for Disk {
    /// The shell's reading: the user's file outside the Workspace, which alone records bypass
    /// consent, and the Workspace's project and local files.
    fn read(&self, workspace: &Path) -> (Vec<(Source, SourceSettings)>, web_search::Service) {
        let user = settings::user_settings_file();
        let (settings, _) = settings::tool_settings(workspace, user.as_deref());
        (settings.sources, settings.web_search)
    }
}
