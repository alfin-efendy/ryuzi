//! A Workspace's project settings file, `.ryuzi/settings.json` (ADR 0005), read only as far as
//! opening the Workspace needs: whether it parses, and whether it sets environment variables.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::domain::workspace::{ProjectSettings, SettingsError};

/// Reads the project settings file of `workspace`. A missing or unreadable file counts as absent.
pub fn project_settings(workspace: &Path) -> ProjectSettings {
    let file = workspace.join(".ryuzi").join("settings.json");
    match fs::read(&file) {
        Ok(bytes) => parse(file, &bytes),
        Err(_) => ProjectSettings::Absent,
    }
}

/// Classifies a settings file's contents. An empty or blank file counts as absent.
fn parse(file: PathBuf, bytes: &[u8]) -> ProjectSettings {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return ProjectSettings::Absent;
    }
    match serde_json::from_slice::<Value>(bytes) {
        Ok(settings) => ProjectSettings::Valid {
            sets_environment: settings
                .get("env")
                .and_then(Value::as_object)
                .is_some_and(|env| !env.is_empty()),
        },
        Err(error) => ProjectSettings::Invalid(SettingsError {
            file,
            line: error.line(),
            // The end of input right after a line break is column 1, not 0.
            column: error.column().max(1),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file() -> PathBuf {
        PathBuf::from(r"D:\w\.ryuzi\settings.json")
    }

    #[test]
    fn a_blank_file_is_absent() {
        assert_eq!(parse(file(), b""), ProjectSettings::Absent);
        assert_eq!(parse(file(), b" \r\n"), ProjectSettings::Absent);
    }

    #[test]
    fn a_non_empty_env_object_sets_environment_variables() {
        assert_eq!(
            parse(file(), br#"{"env": {"A": "1"}, "model": "m"}"#),
            ProjectSettings::Valid {
                sets_environment: true
            }
        );
        assert_eq!(
            parse(file(), br#"{"env": {}, "model": "m"}"#),
            ProjectSettings::Valid {
                sets_environment: false
            }
        );
    }

    #[test]
    fn a_truncated_object_fails_at_line_2_column_1() {
        assert_eq!(
            parse(file(), b"{\"model\": \"claude-opus-4-6\",\n"),
            ProjectSettings::Invalid(SettingsError {
                file: file(),
                line: 2,
                column: 1
            })
        );
    }
}
