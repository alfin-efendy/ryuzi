//! The files a Session assembly reads, on disk: the home directory and the folders of a launch,
//! the hooks of the settings files and plugins, the agent files and the instruction files.

use std::path::{Path, PathBuf};

use super::{agents, hooks, instructions, profile};
use crate::application::assembly::{AgentFiles, Folders, HookFiles, InstructionFiles, Ports};
use crate::application::hooks::PromptHooks;
use crate::application::tools::Attachments;
use crate::domain::agent::Agent;
use crate::domain::context::{Context, SystemOptions};
use crate::domain::plugin::Inventory;
use crate::domain::session::Entrypoint;

/// The machine's files.
pub struct Disk;

impl Disk {
    /// The ports of an assembly that reads the machine's files.
    pub fn ports(&self) -> Ports<'_> {
        Ports {
            folders: self,
            hooks: self,
            agents: self,
            instructions: self,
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
}

impl HookFiles for Disk {
    fn read(
        &self,
        entrypoint: Entrypoint,
        workspace: &Path,
        trusted: bool,
        plugins: &Inventory,
    ) -> (Box<dyn PromptHooks>, Vec<(&'static str, usize)>) {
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

impl InstructionFiles for Disk {
    fn read(
        &self,
        label: &str,
        workspace: &Path,
        system: &SystemOptions,
        added: &[PathBuf],
        additional: &[PathBuf],
        offers_bash: bool,
    ) -> (Context, Option<Box<dyn Attachments + Send>>) {
        let (context, attachments, _) =
            instructions::session(label, workspace, system, added, additional, offers_bash);
        let attachments = attachments.map(|read| Box::new(read) as Box<dyn Attachments + Send>);
        (context, attachments)
    }
}
