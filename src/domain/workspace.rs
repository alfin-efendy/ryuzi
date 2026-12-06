//! What a user decides before a Workspace opens: whether to trust it, and what to do about a
//! project settings file that cannot be read.

use std::path::PathBuf;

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
    /// The Workspace is not trusted. Accepting trusts this Workspace only.
    Trust { sets_environment: bool },
    /// The project settings file cannot be read; continuing skips the whole file.
    InvalidSettings(SettingsError),
}

/// The decisions a launch asks, in order: trust when the Workspace is not trusted, then the
/// project settings file when it does not parse.
pub fn decisions(trusted: bool, settings: &ProjectSettings) -> Vec<Decision> {
    let mut decisions = Vec::new();
    if !trusted {
        let sets_environment = matches!(
            settings,
            ProjectSettings::Valid {
                sets_environment: true
            }
        );
        decisions.push(Decision::Trust { sets_environment });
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

    #[test]
    fn a_trusted_workspace_with_valid_settings_asks_nothing() {
        let settings = ProjectSettings::Valid {
            sets_environment: true,
        };
        assert_eq!(decisions(true, &settings), []);
        assert_eq!(decisions(true, &ProjectSettings::Absent), []);
    }

    #[test]
    fn an_untrusted_workspace_names_what_its_settings_would_set() {
        let settings = ProjectSettings::Valid {
            sets_environment: true,
        };
        assert_eq!(
            decisions(false, &settings),
            [Decision::Trust {
                sets_environment: true
            }]
        );
        assert_eq!(
            decisions(false, &ProjectSettings::Absent),
            [Decision::Trust {
                sets_environment: false
            }]
        );
    }

    #[test]
    fn an_invalid_file_is_asked_about_after_trust() {
        let ProjectSettings::Invalid(error) = invalid() else {
            unreachable!()
        };
        assert_eq!(
            decisions(true, &invalid()),
            [Decision::InvalidSettings(error.clone())]
        );
        assert_eq!(
            decisions(false, &invalid()),
            [
                Decision::Trust {
                    sets_environment: false
                },
                Decision::InvalidSettings(error)
            ]
        );
    }
}
