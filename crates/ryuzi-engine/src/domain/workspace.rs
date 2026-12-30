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

    /// The one folder whose record trusts the Workspace in print mode: the repository's root, or
    /// the Workspace itself, the home directory included. No folder above it counts.
    pub fn print_key<'a>(&'a self, workspace: &'a Path) -> &'a Path {
        match self {
            TrustRoot::Repository(root) => root,
            TrustRoot::Folder | TrustRoot::Home => workspace,
        }
    }

    /// Whether a record trusts `folder` as the check of the folders above a Workspace reads the
    /// records (chunk-48dbct1s.js `KDt`, `VA` and `YA`; fixtures/background/
    /// workflow-names-print.json, n-repo-untrusted): inside a repository, the root's record or
    /// that of `folder` or of any folder between it and the root; outside one, that of `folder`
    /// or of any folder above it.
    pub fn trusts_folder(&self, folder: &Path, accepted: impl Fn(&Path) -> bool) -> bool {
        match self {
            TrustRoot::Repository(root) => {
                accepted(root)
                    || (folder.ancestors())
                        .take_while(|above| above.starts_with(root))
                        .any(accepted)
            }
            TrustRoot::Folder | TrustRoot::Home => folder.ancestors().any(accepted),
        }
    }

    /// The folder that stands for `folder` when the check compares two folders' repositories
    /// (chunk-48dbct1s.js `Jv`): the repository's root, or `folder` itself outside one.
    pub fn key<'a>(&'a self, folder: &'a Path) -> &'a Path {
        match self {
            TrustRoot::Repository(root) => root,
            TrustRoot::Folder | TrustRoot::Home => folder,
        }
    }
}

/// What a project settings file sets that print mode uses before its first request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectValues {
    /// The `env` object's string values, in the file's order.
    pub env: Vec<(String, String)>,
    /// How many `permissions.allow` rules the file has.
    pub allow_rules: usize,
    /// How many `permissions.additionalDirectories` entries the file has.
    pub additional_directories: usize,
}

/// What print mode applies from a project settings file, and what it ignores.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PrintValues {
    /// The env values that apply, over the process environment.
    pub env: Vec<(String, String)>,
    /// The allow rules an untrusted Workspace ignores.
    pub ignored_allow_rules: usize,
    /// The additional directories an untrusted Workspace ignores
    /// (fixtures/settings/additional-directories-print.json).
    pub ignored_additional_directories: usize,
    /// The env names an untrusted Workspace does not apply (ADR 0006), in the file's order.
    pub withheld_env: Vec<String>,
}

impl ProjectValues {
    /// Untrusted, a Workspace's allow rules and additional directories are ignored, and so are
    /// the env values that would change where a request goes or the credentials it carries
    /// (ADR 0006); every other value applies whether or not it is trusted.
    pub fn in_print_mode(self, trusted: bool) -> PrintValues {
        if trusted {
            return PrintValues {
                env: self.env,
                ..PrintValues::default()
            };
        }
        let (withheld, env): (Vec<_>, Vec<_>) = self
            .env
            .into_iter()
            .partition(|(name, _)| changes_destination_or_credentials(name));
        PrintValues {
            env,
            ignored_allow_rules: self.allow_rules,
            ignored_additional_directories: self.additional_directories,
            withheld_env: withheld.into_iter().map(|(name, _)| name).collect(),
        }
    }
}

/// Whether an environment variable names where requests go or credentials they carry: a base
/// URL, an API key, a token, an access key, a credentials file or a proxy (ADR 0006). Custom
/// headers are not included, as the ADR records.
pub fn changes_destination_or_credentials(name: &str) -> bool {
    const SUFFIXES: [&str; 7] = [
        "_BASE_URL",
        "_API_KEY",
        "_TOKEN",
        "_ACCESS_KEY_ID",
        "_SECRET_ACCESS_KEY",
        "_CREDENTIALS",
        "_PROXY",
    ];
    let name = name.to_ascii_uppercase();
    SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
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
    #[cfg(windows)]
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
    fn print_mode_reads_one_key() {
        let ws = Path::new(r"D:\o\repo\sub");
        let root = TrustRoot::Repository(PathBuf::from(r"D:\o\repo"));
        assert_eq!(root.print_key(ws), Path::new(r"D:\o\repo"));
        assert_eq!(TrustRoot::Folder.print_key(ws), ws);
        assert_eq!(TrustRoot::Home.print_key(ws), ws);
    }

    fn values() -> ProjectValues {
        let env = [
            ("ANTHROPIC_BASE_URL", "http://127.0.0.1:9"),
            ("ANTHROPIC_CUSTOM_HEADERS", "X-A: 1"),
            ("anthropic_api_key", "k"),
            ("ANTHROPIC_MODEL", "m"),
            ("https_proxy", "http://p"),
            ("ANTHROPIC_AUTH_TOKEN", "t"),
        ];
        ProjectValues {
            env: env
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            allow_rules: 2,
            additional_directories: 1,
        }
    }

    #[test]
    fn a_trusted_workspace_applies_every_value() {
        assert_eq!(
            values().in_print_mode(true),
            PrintValues {
                env: values().env,
                ignored_allow_rules: 0,
                ignored_additional_directories: 0,
                withheld_env: vec![],
            }
        );
        assert_eq!(
            values().in_print_mode(false).ignored_additional_directories,
            1
        );
    }

    #[test]
    fn an_untrusted_workspace_withholds_destinations_and_credentials() {
        let print = values().in_print_mode(false);
        assert_eq!(
            print.withheld_env,
            [
                "ANTHROPIC_BASE_URL",
                "anthropic_api_key",
                "https_proxy",
                "ANTHROPIC_AUTH_TOKEN"
            ]
        );
        let applied: Vec<&str> = print.env.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(applied, ["ANTHROPIC_CUSTOM_HEADERS", "ANTHROPIC_MODEL"]);
        assert_eq!(print.ignored_allow_rules, 2);
    }

    #[test]
    fn accepting_records_the_workspace_the_root_or_nothing() {
        let ws = Path::new(r"D:\o\repo\sub");
        assert_eq!(TrustRoot::Folder.recorded(ws), Some(ws));
        let root = TrustRoot::Repository(PathBuf::from(r"D:\o\repo"));
        assert_eq!(root.recorded(ws), Some(Path::new(r"D:\o\repo")));
        assert_eq!(TrustRoot::Home.recorded(ws), None);
    }

    /// The folder check of the workflows above a Workspace (workflow-names-print.json,
    /// n-repo-untrusted): inside a repository, a record between the folder and the root trusts
    /// it as the root's does; one above the root or beside the folder does not.
    #[test]
    #[cfg(windows)]
    fn a_folder_in_a_repository_is_trusted_by_a_record_up_to_its_root() {
        let root = TrustRoot::Repository(PathBuf::from(r"D:\o\repo"));
        let ws = Path::new(r"D:\o\repo\ws\deep");
        let records = |list: &'static [&'static str]| {
            move |folder: &Path| list.iter().any(|record| Path::new(record) == folder)
        };
        assert!(root.trusts_folder(ws, records(&[r"D:\o\repo"])));
        assert!(root.trusts_folder(ws, records(&[r"D:\o\repo\ws"])));
        assert!(root.trusts_folder(ws, records(&[r"D:\o\repo\ws\deep"])));
        assert!(!root.trusts_folder(ws, records(&[r"D:\o"])));
        assert!(!root.trusts_folder(ws, records(&[r"D:\o\repo\other"])));
        assert_eq!(root.key(ws), Path::new(r"D:\o\repo"));
    }

    /// Outside a repository, a record of the folder or of any folder above it trusts it, and the
    /// folder stands for itself.
    #[test]
    #[cfg(windows)]
    fn a_folder_outside_a_repository_is_trusted_by_any_record_above_it() {
        let ws = Path::new(r"D:\o\run\ws");
        let above = |folder: &Path| folder == Path::new(r"D:\o");
        assert!(TrustRoot::Folder.trusts_folder(ws, above));
        assert!(!TrustRoot::Folder.trusts_folder(Path::new(r"D:\p"), above));
        assert_eq!(TrustRoot::Folder.key(ws), ws);
    }
}
