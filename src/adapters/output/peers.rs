//! Offline MCP peer entries in the profile and the Workspace's .mcp.json (ADR 0037).

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::profile;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Local,
    User,
    Project,
}

impl Scope {
    pub fn name(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::User => "user",
            Self::Project => "project",
        }
    }

    fn file(self, workspace: &Path) -> Result<PathBuf, String> {
        match self {
            Self::Project => Ok(workspace.join(".mcp.json")),
            Self::Local | Self::User => {
                profile::state_file().ok_or_else(|| "No profile directory for .ryuzi.json".into())
            }
        }
    }
}

type Object = Map<String, Value>;

/// Only an add may create missing objects. Never replace an existing non-object.
fn servers<'a>(
    mut state: &'a mut Object,
    scope: Scope,
    workspace: &Path,
    file: &Path,
    create: bool,
) -> Result<Option<&'a mut Object>, String> {
    let key = profile::project_key(workspace);
    let keys: &[&str] = match scope {
        Scope::Local => &["projects", &key, "mcpServers"],
        Scope::User | Scope::Project => &["mcpServers"],
    };
    for &key in keys {
        let value = if create {
            state.entry(key).or_insert_with(|| json!({}))
        } else if let Some(value) = state.get_mut(key) {
            value
        } else {
            return Ok(None);
        };
        state = value
            .as_object_mut()
            .ok_or_else(|| format!("{}: {key} is not an object", file.display()))?;
    }
    Ok(Some(state))
}

/// Check both files before removing anything, including unapproved project entries.
pub fn find(workspace: &Path, name: &str) -> Result<Scope, String> {
    let profile = Scope::User.file(workspace)?;
    let project = Scope::Project.file(workspace)?;
    let mut state = profile::read_object(&profile, true).map_err(|e| e.to_string())?;
    let mut shared = profile::read_object(&project, true).map_err(|e| e.to_string())?;
    let mut found = Vec::new();
    let mut names = Vec::new();
    for scope in [Scope::Local, Scope::User, Scope::Project] {
        let (object, file) = if scope == Scope::Project {
            (&mut shared, &project)
        } else {
            (&mut state, &profile)
        };
        if let Some(peers) = servers(object, scope, workspace, file, false)? {
            if peers.contains_key(name) {
                found.push(scope);
            }
            names.extend(peers.keys().cloned());
        }
    }
    match found.as_slice() {
        [scope] => Ok(*scope),
        [] => {
            let hint = if names.is_empty() {
                "Run `ryuzi mcp add` to add one.".to_owned()
            } else {
                names.sort();
                names.dedup();
                format!("Configured servers: {}", names.join(", "))
            };
            Err(format!("No MCP server named \"{name}\". {hint}"))
        }
        _ => {
            let scopes = found
                .into_iter()
                .map(Scope::name)
                .collect::<Vec<_>>()
                .join(", ");
            Err(format!(
                "MCP server \"{name}\" exists in multiple scopes: {scopes}"
            ))
        }
    }
}

/// Recheck the entry under the writer's lock. An absent replacement means removal.
pub fn change(
    workspace: &Path,
    scope: Scope,
    name: &str,
    entry: Option<Value>,
) -> Result<PathBuf, String> {
    let file = scope.file(workspace)?;
    let edit = |state: &mut Object| {
        let peers = servers(state, scope, workspace, &file, entry.is_some())?;
        match (peers, entry) {
            (Some(peers), Some(value)) => {
                if peers.contains_key(name) {
                    return Err(format!(
                        "MCP server {name} already exists in {} config",
                        scope.name()
                    ));
                }
                peers.insert(name.into(), value);
            }
            (Some(peers), None) if peers.contains_key(name) => {
                peers.shift_remove(name);
            }
            _ => return Err(format!("No MCP server named \"{name}\".")),
        }
        Ok(())
    };
    let mut result = Ok(());
    let apply = |state: &mut Object| result = edit(state);
    match scope {
        Scope::Project => profile::update_project_peers(&file, apply),
        Scope::Local | Scope::User => profile::update_object(&file, apply),
    }
    .map_err(|e| e.to_string())?;
    result?;
    Ok(file)
}
