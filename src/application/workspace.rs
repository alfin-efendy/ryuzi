//! Opening a Workspace: the decisions asked before the composer, and the one record a decision
//! writes. Nothing here contacts a Provider (ADR 0007).

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

use crate::domain::workspace::{self, Decision, ProjectSettings};

/// The global state a launch reads, and the trust record it writes.
pub trait Profile {
    /// Whether first-run onboarding has been completed.
    fn onboarded(&self) -> bool;
    /// Whether the trust dialog was accepted for exactly this Workspace.
    fn trusts(&self, workspace: &Path) -> bool;
    /// Records that the trust dialog was accepted for this Workspace, and for no other.
    fn record_trust(&mut self, workspace: &Path) -> io::Result<()>;
}

/// A launch in a Workspace, from its first decision to the composer.
pub struct Opening<P> {
    profile: P,
    workspace: PathBuf,
    pending: VecDeque<Decision>,
}

impl<P: Profile> Opening<P> {
    /// `None` when the profile has not completed onboarding, which this build cannot do yet.
    pub fn new(profile: P, workspace: PathBuf, settings: &ProjectSettings) -> Option<Self> {
        if !profile.onboarded() {
            return None;
        }
        let trusted = profile.trusts(&workspace);
        Some(Opening {
            pending: workspace::decisions(trusted, settings).into(),
            profile,
            workspace,
        })
    }

    pub fn workspace(&self) -> &Path {
        &self.workspace
    }

    /// The next decision to ask, or `None` when the composer can open.
    pub fn next_decision(&mut self) -> Option<Decision> {
        self.pending.pop_front()
    }

    /// Trusts this Workspace, after the user accepted the trust dialog.
    pub fn trust(&mut self) -> io::Result<()> {
        self.profile.record_trust(&self.workspace)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::workspace::SettingsError;

    #[derive(Default)]
    struct Memory {
        onboarded: bool,
        trusted: Vec<PathBuf>,
    }

    impl Profile for &mut Memory {
        fn onboarded(&self) -> bool {
            self.onboarded
        }
        fn trusts(&self, workspace: &Path) -> bool {
            self.trusted.iter().any(|path| path == workspace)
        }
        fn record_trust(&mut self, workspace: &Path) -> io::Result<()> {
            self.trusted.push(workspace.to_path_buf());
            Ok(())
        }
    }

    #[test]
    fn a_profile_without_onboarding_does_not_open() {
        let mut profile = Memory::default();
        let opening = Opening::new(&mut profile, "A".into(), &ProjectSettings::Absent);
        assert!(opening.is_none());
    }

    #[test]
    fn accepting_trust_records_this_workspace_only() {
        let mut profile = Memory {
            onboarded: true,
            ..Memory::default()
        };
        let mut opening = Opening::new(&mut profile, "A".into(), &ProjectSettings::Absent).unwrap();
        assert_eq!(
            opening.next_decision(),
            Some(Decision::Trust {
                sets_environment: false
            })
        );
        opening.trust().unwrap();
        assert_eq!(opening.next_decision(), None);
        assert_eq!(profile.trusted, [PathBuf::from("A")]);

        let mut sibling = Opening::new(&mut profile, "B".into(), &ProjectSettings::Absent).unwrap();
        assert!(sibling.next_decision().is_some());
        let mut again = Opening::new(&mut profile, "A".into(), &ProjectSettings::Absent).unwrap();
        assert_eq!(again.next_decision(), None);
    }

    #[test]
    fn an_invalid_file_follows_trust() {
        let mut profile = Memory {
            onboarded: true,
            trusted: vec!["A".into()],
        };
        let error = SettingsError {
            file: r"A\.ryuzi\settings.json".into(),
            line: 2,
            column: 1,
        };
        let settings = ProjectSettings::Invalid(error.clone());
        let mut opening = Opening::new(&mut profile, "A".into(), &settings).unwrap();
        assert_eq!(
            opening.next_decision(),
            Some(Decision::InvalidSettings(error))
        );
        assert_eq!(opening.next_decision(), None);
    }
}
