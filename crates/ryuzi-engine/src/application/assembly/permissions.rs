//! A Session's Policy and Places: one function builds them for both clients, at launch and when
//! the shell's `/resume` picker reopens a Session, with the shell's rules for a reopened
//! journal's saved mode and for the bypass mode.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use super::Folders;
use crate::application::session::{is_uuid, Reopen};
use crate::application::tools::{web_search, Actions, Effects};
use crate::domain::journal::SavedMode;
use crate::domain::permission::{Launch, Mode, Places, Policy, Source, SourceSettings};
use crate::domain::session::Entrypoint;

/// How a Session opens: at launch, by `Entrypoint`, with the kind of reopen the command line asks
/// for, or from the shell's `/resume` picker.
#[derive(Clone, Copy)]
pub enum Opening<'a> {
    Launch(Entrypoint, &'a Reopen),
    Picker,
}

/// What a Session's Policy and Places are built from besides its settings: who opened it, its
/// working folder, the permission mode and rules of the command line, the folders the client
/// asked about and the user approved, and whether a trust record trusts the Workspace.
pub struct Grants<'a> {
    pub entrypoint: Entrypoint,
    pub workspace: &'a Path,
    pub launch: &'a Launch,
    /// Added to the Places as they are: the client already checked them before it asked.
    pub approved: &'a [PathBuf],
    pub trusted: bool,
}

/// The permission settings of a Workspace's settings files, as they are now.
pub trait PermissionSettings {
    /// The permission settings of each settings source of `workspace`, and the web search they
    /// name.
    fn read(&self, workspace: &Path) -> (Vec<(Source, SourceSettings)>, web_search::Service);
}

/// The Calls a client makes outside a Turn on the Actions its Session shares with it, each
/// behind their one lock (D33).
pub trait SessionActions {
    /// For a Session reopened from the shell's `/resume` picker: re-reads the settings, builds
    /// the Policy and the Places of `grants` by the rules of a picker opening and `saved`, the
    /// reopened journal's saved mode, and sets them on the Actions with the web search the
    /// settings name, in the Policy's mode.
    fn resume_picked(
        &self,
        grants: &Grants<'_>,
        saved: Option<SavedMode>,
        settings: &dyn PermissionSettings,
        folders: &dyn Folders,
    );
}

impl<E: Effects> SessionActions for Mutex<Actions<E>> {
    fn resume_picked(
        &self,
        grants: &Grants<'_>,
        saved: Option<SavedMode>,
        settings: &dyn PermissionSettings,
        folders: &dyn Folders,
    ) {
        let (sources, web_search) = settings.read(grants.workspace);
        let sources: Vec<(Source, &SourceSettings)> = sources
            .iter()
            .map(|(source, settings)| (*source, settings))
            .collect();
        let mut launch = grants.launch.clone();
        // Once changed, the mode is no longer the level's (chunk-cw4tx8gp.js `s1`): the Session
        // keeps the mode it is in, over which a picker still restores a saved plan mode
        // (chunk-7efwbsvy.js).
        if launch.level_mode().is_some() {
            let actions = self.lock().unwrap_or_else(PoisonError::into_inner);
            launch.mode = actions.changed_mode();
        }
        let grants = Grants {
            launch: &launch,
            ..*grants
        };
        let (policy, places) = permissions(&grants, &sources, saved, Opening::Picker, folders);
        let mut actions = self.lock().unwrap_or_else(PoisonError::into_inner);
        let mode = policy.mode;
        actions.restore_permissions(policy, places, web_search);
        actions.set_shell_mode(mode);
    }
}

/// The Policy and the Places of a Session of `grants`, under the settings `sources`. A shell
/// Session's mode follows `saved`, the saved mode of the journal it reopens, as `opening` and
/// [`resumed_mode`] say; the shell's bypass mode is available only as [`policy`] says.
pub fn permissions(
    grants: &Grants<'_>,
    sources: &[(Source, &SourceSettings)],
    saved: Option<SavedMode>,
    opening: Opening<'_>,
    folders: &dyn Folders,
) -> (Policy, Places) {
    let mut places = Places::of_launch(
        grants.workspace.to_path_buf(),
        folders.home(),
        grants.launch,
        sources,
        grants.trusted,
        |path| folders.is_dir(path),
    );
    for folder in grants.approved {
        places.add(folder.clone());
    }
    let policy = policy(
        grants.entrypoint,
        grants.launch,
        sources,
        grants.trusted,
        saved,
        opening,
    );
    (policy, places)
}

/// The Policy of a Session opened by `entrypoint`. The shell's mode follows `saved` by
/// [`resumed_mode`], and its bypass mode is available only when the launch confirmed it and asks
/// for it, and the settings do not disable it: a picker re-reads the settings, and cannot grant
/// consent or override a new disable.
pub fn policy(
    entrypoint: Entrypoint,
    launch: &Launch,
    sources: &[(Source, &SourceSettings)],
    trusted: bool,
    saved: Option<SavedMode>,
    opening: Opening<'_>,
) -> Policy {
    let mut policy = Policy::new(launch, sources, trusted);
    if entrypoint == Entrypoint::Print {
        return policy;
    }
    policy.mode = resumed_mode(policy.mode, saved, launch, opening);
    policy.bypass_available = launch.bypass_confirmed
        && (launch.skip || launch.allow_skip || policy.mode == Mode::BypassPermissions)
        && !launch.bypass_disabled(sources);
    if policy.mode == Mode::BypassPermissions && !policy.bypass_available {
        policy.mode = Mode::Default;
    }
    policy
}

/// The mode a shell Session starts in: `start`, the mode of the launch and the settings, or the
/// `saved` mode of the journal it reopens where the comparator's shell restores it. The mode of
/// `--proactivity` stands over any saved one (chunk-rh5zq3bb.js; not recorded).
pub fn resumed_mode(
    start: Mode,
    saved: Option<SavedMode>,
    launch: &Launch,
    opening: Opening<'_>,
) -> Mode {
    use Mode::{AcceptEdits, BypassPermissions, Default, DontAsk, Plan};
    use Opening::{Launch, Picker};
    use Reopen::{Continue, Fork, Resume};
    if launch.skip || start == BypassPermissions || launch.level_mode().is_some() {
        return start;
    }
    // MEASURED-5 and MEASURED-6. Only a direct resume also overrides dontAsk.
    if saved == Some(SavedMode::QuestionSwitch) {
        return match opening {
            _ if launch.mode.is_some() => start,
            Launch(Entrypoint::Shell, Resume(id))
                if is_uuid(id) && matches!(start, Default | DontAsk) =>
            {
                AcceptEdits
            }
            Launch(Entrypoint::Shell, Continue) if start == Default => AcceptEdits,
            Launch(Entrypoint::Shell, Fork { source, id: None }) if start == Default => {
                match source.as_ref() {
                    Resume(id) if is_uuid(id) => AcceptEdits,
                    Continue => AcceptEdits,
                    _ => start,
                }
            }
            _ => start,
        };
    }
    let Some(SavedMode::PromptOrKey(mode @ (Plan | AcceptEdits))) = saved else {
        return start;
    };
    // MEASURED-1 through MEASURED-4. The in-shell picker can override an option.
    match opening {
        Picker if mode == Plan => Plan,
        _ if launch.mode.is_some() => start,
        Launch(Entrypoint::Shell, Resume(id)) if is_uuid(id) => {
            if start == DontAsk && mode == Plan {
                start
            } else {
                mode
            }
        }
        Launch(Entrypoint::Shell, Continue) if start != DontAsk => mode,
        Launch(Entrypoint::Shell, Fork { source, id: None }) if mode == AcceptEdits => {
            match source.as_ref() {
                Resume(id) if is_uuid(id) && matches!(start, Default | Plan) => AcceptEdits,
                Continue if start == Default => AcceptEdits,
                _ => start,
            }
        }
        _ => start,
    }
}
