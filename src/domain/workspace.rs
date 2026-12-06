//! What a user decides before a Workspace opens: whether to trust it, and what to do about a
//! project settings file that cannot be read.

use std::path::{Path, PathBuf};

/// Where a Workspace's trust is decided, and what accepting the trust dialog records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustRoot {
    /// Outside a git repository: a record for the Workspace or any folder above it trusts it, and
    /// accepting records the Workspace.
    Folder,
    /// Inside the git repository with this root: only the root's record trusts the Workspace,
    /// and accepting records the root.
    Repository(PathBuf),
    /// The home directory: accepting trusts it for this session only and records nothing.
    Home,
}

impl TrustRoot {
    /// The trust root of `workspace`, given the root of the git repository it is in, if any, and
    /// the user's home directory.
    pub fn of(workspace: &Path, repository: Option<PathBuf>, home: Option<&Path>) -> TrustRoot {
        if home == Some(workspace) {
            return TrustRoot::Home;
        }
        repository.map_or(TrustRoot::Folder, TrustRoot::Repository)
    }

    /// Whether `workspace` is trusted, given whether a record accepts a folder.
    pub fn trusts(&self, workspace: &Path, accepted: impl Fn(&Path) -> bool) -> bool {
        match self {
            TrustRoot::Repository(root) => accepted(root),
            TrustRoot::Folder | TrustRoot::Home => workspace.ancestors().any(accepted),
        }
    }

    /// The folder whose record accepting the trust dialog writes; `None` for the home directory.
    pub fn recorded<'a>(&'a self, workspace: &'a Path) -> Option<&'a Path> {
        match self {
            TrustRoot::Folder => Some(workspace),
            TrustRoot::Repository(root) => Some(root),
            TrustRoot::Home => None,
        }
    }
}

/// A Workspace's project settings file, as far as opening the Workspace needs to know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectSettings {
    /// No file, or an empty one.
    Absent,
    /// A file that parses; `sets_environment` when it holds a non-empty `env` object.
    Valid { sets_environment: bool },
    /// A file that does not parse.
    Invalid(SettingsError),
}

/// Where a project settings file stopped parsing: 1-based line and column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsError {
    pub file: PathBuf,
    pub line: usize,
    pub column: usize,
}

/// A decision asked before the composer opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// The Workspace is not trusted. Accepting trusts what `root` names, and nothing else.
    Trust {
        sets_environment: bool,
        root: TrustRoot,
    },
    /// The project settings file cannot be read; continuing skips the whole file.
    InvalidSettings(SettingsError),
}

/// The decisions a launch asks, in order: trust when the Workspace is not trusted, then the
/// project settings file when it does not parse.
pub fn decisions(trusted: bool, root: &TrustRoot, settings: &ProjectSettings) -> Vec<Decision> {
    let mut decisions = Vec::new();
    if !trusted {
        let sets_environment = matches!(
            settings,
            ProjectSettings::Valid {
                sets_environment: true
            }
        );
        decisions.push(Decision::Trust {
            sets_environment,
            root: root.clone(),
        });
    }
    if let ProjectSettings::Invalid(error) = settings {
        decisions.push(Decision::InvalidSettings(error.clone()));
    }
    decisions
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invalid() -> ProjectSettings {
        ProjectSettings::Invalid(SettingsError {
            file: PathBuf::from(r"D:\w\.ryuzi\settings.json"),
            line: 2,
            column: 1,
        })
    }

    fn trust(sets_environment: bool) -> Decision {
        Decision::Trust {
            sets_environment,
            root: TrustRoot::Folder,
        }
    }

    #[test]
    fn a_trusted_workspace_with_valid_settings_asks_nothing() {
        let settings = ProjectSettings::Valid {
            sets_environment: true,
        };
        assert_eq!(decisions(true, &TrustRoot::Folder, &settings), []);
        assert_eq!(
            decisions(true, &TrustRoot::Folder, &ProjectSettings::Absent),
            []
        );
    }

    #[test]
    fn an_untrusted_workspace_names_what_its_settings_would_set() {
        let settings = ProjectSettings::Valid {
            sets_environment: true,
        };
        assert_eq!(
            decisions(false, &TrustRoot::Folder, &settings),
            [trust(true)]
        );
        assert_eq!(
            decisions(false, &TrustRoot::Folder, &ProjectSettings::Absent),
            [trust(false)]
        );
        let root = TrustRoot::Repository(PathBuf::from(r"D:\r"));
        assert_eq!(
            decisions(false, &root, &ProjectSettings::Absent),
            [Decision::Trust {
                sets_environment: false,
                root: root.clone()
            }]
        );
    }

    #[test]
    fn an_invalid_file_is_asked_about_after_trust() {
        let ProjectSettings::Invalid(error) = invalid() else {
            unreachable!()
        };
        assert_eq!(
            decisions(true, &TrustRoot::Folder, &invalid()),
            [Decision::InvalidSettings(error.clone())]
        );
        assert_eq!(
            decisions(false, &TrustRoot::Folder, &invalid()),
            [trust(false), Decision::InvalidSettings(error)]
        );
    }

    #[test]
    fn the_home_directory_comes_before_a_repository() {
        let home = Path::new(r"D:\h");
        let repo = || Some(PathBuf::from(r"D:\h\r"));
        assert_eq!(TrustRoot::of(home, None, Some(home)), TrustRoot::Home);
        assert_eq!(TrustRoot::of(home, repo(), Some(home)), TrustRoot::Home);
        assert_eq!(
            TrustRoot::of(&home.join(r"r\s"), repo(), Some(home)),
            TrustRoot::Repository(PathBuf::from(r"D:\h\r"))
        );
        assert_eq!(
            TrustRoot::of(&home.join("w"), None, Some(home)),
            TrustRoot::Folder
        );
        assert_eq!(
            TrustRoot::of(&home.join("w"), None, None),
            TrustRoot::Folder
        );
    }

    #[test]
    fn outside_a_repository_a_record_above_the_workspace_trusts_it() {
        let accepted = |folder: &Path| folder == Path::new(r"D:\p\ws");
        let root = TrustRoot::Folder;
        assert!(root.trusts(Path::new(r"D:\p\ws"), accepted));
        assert!(root.trusts(Path::new(r"D:\p\ws\child\grandchild"), accepted));
        assert!(!root.trusts(Path::new(r"D:\p"), accepted));
        assert!(!root.trusts(Path::new(r"D:\p\ws-other"), accepted));
        assert!(TrustRoot::Home.trusts(Path::new(r"D:\p\ws"), accepted));
    }

    #[test]
    fn inside_a_repository_only_the_root_record_counts() {
        let root = TrustRoot::Repository(PathBuf::from(r"D:\o\repo"));
        let sub = Path::new(r"D:\o\repo\sub");
        assert!(root.trusts(sub, |folder| folder == Path::new(r"D:\o\repo")));
        assert!(!root.trusts(sub, |folder| folder == sub));
        assert!(!root.trusts(sub, |folder| folder == Path::new(r"D:\o")));
    }

    #[test]
    fn accepting_records_the_workspace_the_root_or_nothing() {
        let ws = Path::new(r"D:\o\repo\sub");
        assert_eq!(TrustRoot::Folder.recorded(ws), Some(ws));
        let root = TrustRoot::Repository(PathBuf::from(r"D:\o\repo"));
        assert_eq!(root.recorded(ws), Some(Path::new(r"D:\o\repo")));
        assert_eq!(TrustRoot::Home.recorded(ws), None);
    }
}
