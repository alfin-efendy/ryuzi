//! The global state file, `.ryuzi.json` (ADR 0004): in `RYUZI_CONFIG_DIR` when it is set, and
//! otherwise in the home directory. Trust is recorded under `projects`, keyed by the Workspace's
//! absolute path with forward slashes, as `hasTrustDialogAccepted`.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use crate::application::workspace::Profile;

/// The global state file as it was read at launch.
pub struct GlobalState {
    path: PathBuf,
    state: Map<String, Value>,
}

impl GlobalState {
    /// Reads the global state file. `None` when there is no profile location, or when the file is
    /// missing or is not a JSON object: such a profile has not completed onboarding.
    pub fn load() -> Option<GlobalState> {
        let path = profile_dir()?.join(".ryuzi.json");
        let bytes = fs::read(&path).ok()?;
        match serde_json::from_slice(&bytes).ok()? {
            Value::Object(state) => Some(GlobalState { path, state }),
            _ => None,
        }
    }
}

impl Profile for GlobalState {
    fn onboarded(&self) -> bool {
        self.state.get("hasCompletedOnboarding") == Some(&Value::Bool(true))
    }

    fn trusts(&self, workspace: &Path) -> bool {
        trusts(&self.state, workspace)
    }

    fn record_trust(&mut self, workspace: &Path) -> io::Result<()> {
        add_trust(&mut self.state, workspace);
        let mut text = serde_json::to_string_pretty(&self.state)?;
        text.push('\n');
        fs::write(&self.path, text)
    }
}

/// The directory that holds the global state file.
fn profile_dir() -> Option<PathBuf> {
    let home = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    ["RYUZI_CONFIG_DIR", home]
        .into_iter()
        .find_map(|name| env::var_os(name).filter(|dir| !dir.is_empty()))
        .map(PathBuf::from)
}

/// The key a Workspace has under `projects`: its absolute path with forward slashes.
fn project_key(workspace: &Path) -> String {
    workspace.to_string_lossy().replace('\\', "/")
}

fn trusts(state: &Map<String, Value>, workspace: &Path) -> bool {
    state
        .get("projects")
        .and_then(|projects| projects.get(project_key(workspace)))
        .and_then(|project| project.get("hasTrustDialogAccepted"))
        == Some(&Value::Bool(true))
}

/// Marks this Workspace trusted and keeps every other key.
fn add_trust(state: &mut Map<String, Value>, workspace: &Path) {
    let projects = state
        .entry("projects")
        .or_insert_with(|| Value::Object(Map::new()));
    if !projects.is_object() {
        *projects = Value::Object(Map::new());
    }
    let project = projects
        .as_object_mut()
        .expect("projects is an object")
        .entry(project_key(workspace))
        .or_insert_with(|| Value::Object(Map::new()));
    if !project.is_object() {
        *project = Value::Object(Map::new());
    }
    project
        .as_object_mut()
        .expect("the project entry is an object")
        .insert("hasTrustDialogAccepted".into(), Value::Bool(true));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(text: &str) -> Map<String, Value> {
        let Value::Object(state) = serde_json::from_str(text).unwrap() else {
            panic!("not an object")
        };
        state
    }

    #[test]
    fn trust_is_read_for_the_exact_workspace() {
        let state =
            object(r#"{"projects": {"D:/w/A": {"hasTrustDialogAccepted": true}, "D:/w/B": {}}}"#);
        assert!(trusts(&state, Path::new(r"D:\w\A")));
        assert!(!trusts(&state, Path::new(r"D:\w\B")));
        assert!(!trusts(&state, Path::new(r"D:\w\A\child")));
        assert!(!trusts(&state, Path::new(r"D:\w")));
    }

    #[test]
    fn recording_trust_keeps_the_rest_of_the_state() {
        let mut state = object(
            r#"{"hasCompletedOnboarding": true, "theme": "auto",
                "projects": {"D:/w/B": {"other": 1}}}"#,
        );
        add_trust(&mut state, Path::new(r"D:\w\A"));
        let expected = object(
            r#"{"hasCompletedOnboarding": true, "theme": "auto",
                "projects": {"D:/w/A": {"hasTrustDialogAccepted": true}, "D:/w/B": {"other": 1}}}"#,
        );
        assert_eq!(state, expected);
    }

    #[test]
    fn recording_trust_replaces_entries_that_are_not_objects() {
        let mut state = object(r#"{"projects": []}"#);
        add_trust(&mut state, Path::new(r"D:\w\A"));
        assert!(trusts(&state, Path::new(r"D:\w\A")));
    }
}
