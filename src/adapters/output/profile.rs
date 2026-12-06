//! The global state file, `.ryuzi.json` (ADR 0004): in `RYUZI_CONFIG_DIR` when it is set, and
//! otherwise in the home directory. Trust is recorded under `projects`, keyed by the Workspace's
//! absolute path with forward slashes, as `hasTrustDialogAccepted`.

use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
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
        GlobalState::read(state_file()?)
    }

    fn read(path: PathBuf) -> Option<GlobalState> {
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

    fn accepted(&self, folder: &Path) -> bool {
        trusts(&self.state, folder)
    }

    /// Reads the file again, so that what another launch wrote since this one read it is kept,
    /// adds the trust record and replaces the file. A failure names the file.
    fn record_trust(&mut self, folder: &Path) -> io::Result<()> {
        let path = &self.path;
        let named =
            |error: io::Error| io::Error::new(error.kind(), format!("{}: {error}", path.display()));
        let mut state = match serde_json::from_slice(&fs::read(path).map_err(named)?) {
            Ok(Value::Object(state)) => state,
            Ok(_) => return Err(named(io::Error::other("not a JSON object"))),
            Err(error) => return Err(named(error.into())),
        };
        add_trust(&mut state, folder);
        let mut text = serde_json::to_string_pretty(&state)?;
        text.push('\n');
        replace(path, |file| file.write_all(text.as_bytes())).map_err(named)?;
        self.state = state;
        Ok(())
    }
}

/// Replaces the file at `path` with what `write` writes. The new contents go to a file of their
/// own in the same directory, which then takes the old file's place, so that a write that stops
/// part way leaves the old file whole.
fn replace(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let new = path.with_file_name(name);
    let written = File::create(&new).and_then(|mut file| {
        write(&mut file)?;
        file.sync_all()
    });
    let replaced = written.and_then(|()| fs::rename(&new, path));
    if replaced.is_err() {
        let _ = fs::remove_file(&new);
    }
    replaced
}

/// The global state file's path, whether or not it exists.
pub fn state_file() -> Option<PathBuf> {
    Some(profile_dir()?.join(".ryuzi.json"))
}

/// The directory that holds the global state file.
fn profile_dir() -> Option<PathBuf> {
    env::var_os("RYUZI_CONFIG_DIR")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(home_dir)
}

/// The user's home directory: `USERPROFILE` on Windows and `HOME` elsewhere.
pub fn home_dir() -> Option<PathBuf> {
    let name = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    env::var_os(name)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
}

/// The key a folder has under `projects`: its absolute path with forward slashes.
pub fn project_key(workspace: &Path) -> String {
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

    /// A directory of its own under the test root, removed with its contents when dropped.
    /// `RYUZI_TEST_ROOT` when it is set, and otherwise the temporary directory; a root in the
    /// home directory fails the test.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let root = env::var_os("RYUZI_TEST_ROOT").map_or_else(env::temp_dir, PathBuf::from);
            for home in ["USERPROFILE", "HOME"].into_iter().filter_map(env::var_os) {
                assert!(
                    home.is_empty() || !root.starts_with(&home),
                    "{root:?} lies in the home directory: set RYUZI_TEST_ROOT, TEMP and TMP \
                     outside it"
                );
            }
            let dir = root.join(format!("ryuzi-unit-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        fn names(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_grant_written_since_launch_is_kept() {
        let scratch = Scratch::new("concurrent-grant");
        let path = scratch.0.join(".ryuzi.json");
        fs::write(&path, "{\n  \"hasCompletedOnboarding\": true\n}\n").unwrap();
        let mut launched = GlobalState::read(path.clone()).unwrap();
        // Another launch accepts the trust dialog in B while this one shows it for A.
        let other = "{\n  \"hasCompletedOnboarding\": true,\n  \"projects\": {\n    \"D:/w/B\": {\n      \"hasTrustDialogAccepted\": true\n    }\n  }\n}\n";
        fs::write(&path, other).unwrap();

        launched.record_trust(Path::new(r"D:\w\A")).unwrap();
        let state = object(&fs::read_to_string(&path).unwrap());
        assert!(trusts(&state, Path::new(r"D:\w\A")));
        assert!(
            trusts(&state, Path::new(r"D:\w\B")),
            "the other grant was lost"
        );
    }

    #[test]
    fn recording_trust_keeps_the_order_of_every_key() {
        let scratch = Scratch::new("key-order");
        let path = scratch.0.join(".ryuzi.json");
        let before = "{\n  \"zeta\": 1,\n  \"hasCompletedOnboarding\": true,\n  \"projects\": {\n    \"D:/w/B\": {\n      \"z\": 1,\n      \"a\": 2\n    }\n  },\n  \"alpha\": {\n    \"y\": 1,\n    \"x\": 2\n  }\n}\n";
        fs::write(&path, before).unwrap();
        let mut launched = GlobalState::read(path.clone()).unwrap();

        launched.record_trust(Path::new(r"D:\w\A")).unwrap();
        let after = "{\n  \"zeta\": 1,\n  \"hasCompletedOnboarding\": true,\n  \"projects\": {\n    \"D:/w/B\": {\n      \"z\": 1,\n      \"a\": 2\n    },\n    \"D:/w/A\": {\n      \"hasTrustDialogAccepted\": true\n    }\n  },\n  \"alpha\": {\n    \"y\": 1,\n    \"x\": 2\n  }\n}\n";
        assert_eq!(fs::read_to_string(&path).unwrap(), after);
    }

    #[test]
    fn an_interrupted_write_leaves_the_old_file() {
        let scratch = Scratch::new("interrupted");
        let path = scratch.0.join(".ryuzi.json");
        let old = "{\n  \"hasCompletedOnboarding\": true\n}\n";
        fs::write(&path, old).unwrap();

        let result = replace(&path, |file| {
            file.write_all(b"{\n  \"hasCompleted")?;
            Err(io::Error::other("interrupted"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), old);
        assert_eq!(scratch.names(), [".ryuzi.json"]);
    }

    #[test]
    fn a_failed_write_names_the_file() {
        let scratch = Scratch::new("failed-write");
        let profile = scratch.0.join("profile");
        fs::create_dir(&profile).unwrap();
        let path = profile.join(".ryuzi.json");
        fs::write(&path, "{\"hasCompletedOnboarding\": true}").unwrap();
        let mut launched = GlobalState::read(path.clone()).unwrap();
        fs::remove_dir_all(&profile).unwrap();

        let error = launched.record_trust(Path::new(r"D:\w\A")).unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains(&path.display().to_string()),
            "{message:?} does not name {path:?}"
        );
    }
}
