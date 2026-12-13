//! Opening a Workspace: the decisions asked before the composer, and the one record a decision
//! writes. Nothing here contacts a Provider (ADR 0007).

use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

use crate::domain::workspace::{self, Decision, ProjectSettings, TrustRoot};

/// The global state a launch reads, and the trust record it writes.
pub trait Profile {
    /// Whether first-run onboarding has been completed.
    fn onboarded(&self) -> bool;
    /// Whether the trust dialog was accepted for exactly this folder.
    fn accepted(&self, folder: &Path) -> bool;
    /// Records that the trust dialog was accepted for this folder, and for no other.
    fn record_trust(&mut self, folder: &Path) -> io::Result<()>;
}

/// A launch in a Workspace, from its first decision to the composer.
pub struct Opening<P> {
    profile: P,
    workspace: PathBuf,
    root: TrustRoot,
    pending: VecDeque<Decision>,
}

impl<P: Profile> Opening<P> {
    /// `None` when the profile has not completed onboarding, which this build cannot do yet.
    pub fn new(
        profile: P,
        workspace: PathBuf,
        root: TrustRoot,
        settings: &ProjectSettings,
    ) -> Option<Self> {
        if !profile.onboarded() {
            return None;
        }
        let trusted = root.trusts(&workspace, |folder| profile.accepted(folder));
        Some(Opening {
            pending: workspace::decisions(trusted, &root, settings).into(),
            profile,
            workspace,
            root,
        })
    }

    pub fn workspace(&self) -> &Path {
        &self.workspace
    }

    /// The next decision to ask, or `None` when the composer can open.
    pub fn next_decision(&mut self) -> Option<Decision> {
        self.pending.pop_front()
    }

    /// Trusts this Workspace, after the user accepted the trust dialog: records the folder its
    /// trust root names, or nothing for the home directory, whose trust lasts this session.
    pub fn trust(&mut self) -> io::Result<()> {
        match self.root.recorded(&self.workspace) {
            Some(folder) => self.profile.record_trust(folder),
            None => Ok(()),
        }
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
        fn accepted(&self, folder: &Path) -> bool {
            self.trusted.iter().any(|path| path == folder)
        }
        fn record_trust(&mut self, folder: &Path) -> io::Result<()> {
            self.trusted.push(folder.to_path_buf());
            Ok(())
        }
    }

    fn onboarded() -> Memory {
        Memory {
            onboarded: true,
            ..Memory::default()
        }
    }

    fn open<'a>(
        profile: &'a mut Memory,
        workspace: &str,
        root: TrustRoot,
    ) -> Opening<&'a mut Memory> {
        Opening::new(profile, workspace.into(), root, &ProjectSettings::Absent).unwrap()
    }

    #[test]
    fn a_profile_without_onboarding_does_not_open() {
        let mut profile = Memory::default();
        let opening = Opening::new(
            &mut profile,
            "A".into(),
            TrustRoot::Folder,
            &ProjectSettings::Absent,
        );
        assert!(opening.is_none());
    }

    #[test]
    #[cfg(windows)]
    fn accepting_trust_records_this_workspace_only() {
        let mut profile = onboarded();
        let mut opening = open(&mut profile, "A", TrustRoot::Folder);
        assert_eq!(
            opening.next_decision(),
            Some(Decision::Trust {
                sets_environment: false,
                root: TrustRoot::Folder
            })
        );
        opening.trust().unwrap();
        assert_eq!(opening.next_decision(), None);
        assert_eq!(profile.trusted, [PathBuf::from("A")]);

        assert!(open(&mut profile, "B", TrustRoot::Folder)
            .next_decision()
            .is_some());
        assert_eq!(
            open(&mut profile, "A", TrustRoot::Folder).next_decision(),
            None
        );
        assert_eq!(
            open(&mut profile, r"A\child", TrustRoot::Folder).next_decision(),
            None
        );
    }

    #[test]
    fn accepting_in_a_repository_records_its_root() {
        let mut profile = onboarded();
        let root = || TrustRoot::Repository(PathBuf::from(r"o\repo"));
        let mut opening = open(&mut profile, r"o\repo\sub", root());
        assert!(opening.next_decision().is_some());
        opening.trust().unwrap();
        assert_eq!(profile.trusted, [PathBuf::from(r"o\repo")]);
        assert_eq!(
            open(&mut profile, r"o\repo\sub2", root()).next_decision(),
            None
        );
        assert!(open(&mut profile, "o", TrustRoot::Folder)
            .next_decision()
            .is_some());
    }

    #[test]
    fn accepting_in_the_home_directory_records_nothing() {
        let mut profile = onboarded();
        let mut opening = open(&mut profile, "h", TrustRoot::Home);
        assert!(opening.next_decision().is_some());
        opening.trust().unwrap();
        assert_eq!(opening.next_decision(), None);
        assert!(profile.trusted.is_empty());
        assert!(open(&mut profile, "h", TrustRoot::Home)
            .next_decision()
            .is_some());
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
        let mut opening =
            Opening::new(&mut profile, "A".into(), TrustRoot::Folder, &settings).unwrap();
        assert_eq!(
            opening.next_decision(),
            Some(Decision::InvalidSettings(error))
        );
        assert_eq!(opening.next_decision(), None);
    }
}
