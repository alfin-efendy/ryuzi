//! A Workspace's project settings file, `.ryuzi/settings.json` (ADR 0005), read only as far as
//! opening the Workspace needs: whether it parses and whether it sets environment variables, and
//! in print mode its environment values and the number of its allow rules.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::domain::workspace::{ProjectSettings, ProjectValues, SettingsError};

/// The project settings file of `workspace`, relative to it.
pub const PROJECT_FILE: &str = ".ryuzi/settings.json";

/// Reads the project settings file of `workspace`. A missing or unreadable file counts as absent.
pub fn project_settings(workspace: &Path) -> ProjectSettings {
    let file = workspace.join(".ryuzi").join("settings.json");
    match fs::read(&file) {
        Ok(bytes) => parse(file, &bytes),
        Err(_) => ProjectSettings::Absent,
    }
}

/// The values print mode uses from the project settings file of `workspace`. A missing,
/// unreadable or invalid file sets nothing.
pub fn project_values(workspace: &Path) -> ProjectValues {
    let file = workspace.join(".ryuzi").join("settings.json");
    fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .map(|settings| values(&settings))
        .unwrap_or_default()
}

/// The `env` object's string values, in the file's order, and the number of allow rules.
fn values(settings: &Value) -> ProjectValues {
    let env = settings
        .get("env")
        .and_then(Value::as_object)
        .map(|env| {
            env.iter()
                .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    let allow_rules = settings
        .pointer("/permissions/allow")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    ProjectValues { env, allow_rules }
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
    fn print_mode_reads_string_env_values_in_order_and_counts_allow_rules() {
        let settings = serde_json::from_str(
            r#"{"env": {"Z": "1", "A": "2", "N": 3}, "permissions": {"allow": ["a", "b"]}}"#,
        )
        .unwrap();
        assert_eq!(
            values(&settings),
            ProjectValues {
                env: vec![("Z".into(), "1".into()), ("A".into(), "2".into())],
                allow_rules: 2,
            }
        );
        let empty = serde_json::from_str(r#"{"permissions": {"deny": ["a"]}}"#).unwrap();
        assert_eq!(values(&empty), ProjectValues::default());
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
