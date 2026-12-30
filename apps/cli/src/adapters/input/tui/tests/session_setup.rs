//! Shell test setup through the engine's Session assembly.

use super::super::conversation::SharedActions;
use super::*;
use crate::adapters::output::assembly::Disk;
use crate::adapters::output::commands;
use crate::application::assembly::{self, Grants, PermissionSettings};
use crate::application::tools::web_search::Service;

/// The shell's Policy and Places in `workspace`, with the web search the settings name: the rules
/// of the user, project and local settings files of the open (trusted) Workspace, judged against
/// it, the folders the settings files and the accepted `--add-dir` folders add, and the home
/// directory. The shell uses print mode's precedence for `--permission-mode` and the settings'
/// `defaultMode` (fixtures/settings/permission-default-mode-and-bypass-120x40.json). The engine
/// builds them, by the shell's rules for a saved mode (`assembly::permissions`).
pub(super) fn shell_permissions(
    workspace: &Path,
    launch: &permission::Launch,
    approved: &[PathBuf],
    saved: Option<SavedMode>,
    opening: ModeOpening<'_>,
) -> (Policy, Places, Service) {
    let (settings, web_search) = Disk.read(workspace);
    let sources: Vec<_> = settings
        .iter()
        .map(|(source, settings)| (*source, settings))
        .collect();
    let (policy, places) = assembly::permissions(
        &shell_grants(workspace, launch, approved),
        &sources,
        saved,
        opening,
        &Disk,
    );
    (policy, places, web_search)
}

/// What the shell's Policy and Places are built from besides the settings: a trusted Workspace.
fn shell_grants<'a>(
    workspace: &'a Path,
    launch: &'a permission::Launch,
    approved: &'a [PathBuf],
) -> Grants<'a> {
    Grants {
        entrypoint: Entrypoint::Shell,
        workspace,
        launch,
        approved,
        trusted: true,
    }
}

/// The shell's Policy, by the engine's rules for a saved mode and the bypass mode
/// (`assembly::policy`).
pub(super) fn shell_policy(
    launch: &permission::Launch,
    sources: &[(Source, &permission::SourceSettings)],
    saved: Option<SavedMode>,
    opening: ModeOpening<'_>,
) -> Policy {
    assembly::policy(Entrypoint::Shell, launch, sources, true, saved, opening)
}

/// The shell's Actions, as its Session assembly builds them: with Git Bash and the local files,
/// the web search the settings name, the skills, and all four client capabilities with the shell
/// entrypoint.
pub(super) fn shell_actions(
    workspace: &Path,
    launch: &permission::Launch,
    approved: &[PathBuf],
    reopen: &cli::Reopen,
    saved: Option<SavedMode>,
    skills: Option<&Skills>,
) -> SharedActions {
    let (settings, web_search) = Disk.read(workspace);
    let environment = |name: &str| std::env::var(name).ok();
    let effects: Box<dyn Effects + Send> = Box::new(tools::Local::new(environment, false));
    let mut actions = assembly::actions(
        &shell_grants(workspace, launch, approved),
        &settings,
        saved,
        ModeOpening::Launch(Entrypoint::Shell, reopen),
        false,
        effects,
        &Disk,
        &environment,
    )
    .with_web_search(web_search);
    if let Some(skills) = skills {
        actions = actions.with_skills(
            skills.catalog.clone(),
            commands::expand_skill,
            commands::beside,
        );
    }
    let actions = actions.for_client(ClientCapabilities::all(), Entrypoint::Shell);
    Arc::new(Mutex::new(actions))
}
