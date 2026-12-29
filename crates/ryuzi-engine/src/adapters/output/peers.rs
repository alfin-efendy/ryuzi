//! Offline MCP peer entries in the profile and the Workspace's .mcp.json (ADR 0037).

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::{profile, safe_mode};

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

/// The entries `ryuzi mcp add` saved outside the Workspace's files, each scope in the state
/// file's order.
#[derive(Default)]
pub struct Saved {
    pub user: Object,
    pub local: Object,
}

/// The user scope's entries and those of `workspace`'s local scope. A state file that cannot be
/// read gives none, and a member on a scope's path that is not an object gives none for that
/// scope: a launch goes on without them and says nothing, as it does when it reads the trust
/// record from the same file. Safe mode starts none of them.
pub fn saved(workspace: &Path) -> Saved {
    if safe_mode::on() {
        return Saved::default();
    }
    let Ok(file) = Scope::User.file(workspace) else {
        return Saved::default();
    };
    match profile::read_object(&file, true) {
        Ok(mut state) => saved_in(&mut state, workspace, &file),
        Err(_) => Saved::default(),
    }
}

fn saved_in(state: &mut Object, workspace: &Path, file: &Path) -> Saved {
    let mut take = |scope| match servers(state, scope, workspace, file, false) {
        Ok(Some(entries)) => std::mem::take(entries),
        _ => Object::new(),
    };
    Saved {
        user: take(Scope::User),
        local: take(Scope::Local),
    }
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

/// The panel's per-workspace switch is separate from .mcp.json approval.
pub fn disable(file: &Path, workspace: &Path, name: &str) -> Result<(), String> {
    let mut saved = false;
    profile::update_object(file, |state| {
        let Some(projects) = state
            .entry("projects")
            .or_insert_with(|| json!({}))
            .as_object_mut()
        else {
            return;
        };
        let Some(project) = projects
            .entry(profile::project_key(workspace))
            .or_insert_with(|| json!({}))
            .as_object_mut()
        else {
            return;
        };
        let Some(names) = project
            .entry("disabledMcpServers")
            .or_insert_with(|| json!([]))
            .as_array_mut()
        else {
            return;
        };
        if !names.iter().any(|entry| entry == name) {
            names.push(json!(name));
        }
        saved = true;
    })
    .map_err(|error| error.to_string())?;
    saved
        .then_some(())
        .ok_or_else(|| format!("Invalid MCP settings in {}", file.display()))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn saved_of(state: Value) -> (Vec<String>, Vec<String>) {
        let Value::Object(mut state) = state else {
            unreachable!()
        };
        let saved = saved_in(&mut state, Path::new("/ws"), Path::new("state"));
        let names = |entries: Object| entries.keys().cloned().collect();
        (names(saved.user), names(saved.local))
    }

    #[test]
    fn both_scopes_come_back_in_the_files_order() {
        let mut state = json!({
            "mcpServers": {"z": {"command": "z"}, "a": {"command": "a"}},
            "projects": {
                "/other": {"mcpServers": {"elsewhere": {"command": "e"}}},
                "/ws": {"hasTrustDialogAccepted": true, "mcpServers": {"y": {}, "b": {}}}
            }
        });
        let Value::Object(state) = &mut state else {
            unreachable!()
        };
        let saved = saved_in(state, Path::new("/ws"), Path::new("state"));
        assert_eq!(
            Value::Object(saved.user),
            json!({"z": {"command": "z"}, "a": {"command": "a"}})
        );
        assert_eq!(saved.local.keys().collect::<Vec<_>>(), ["y", "b"]);
    }

    #[test]
    fn a_missing_member_gives_no_entry() {
        let none = (Vec::new(), Vec::new());
        assert_eq!(saved_of(json!({})), none);
        assert_eq!(saved_of(json!({"projects": {}})), none);
        assert_eq!(saved_of(json!({"projects": {"/ws": {}}})), none);
        assert_eq!(
            saved_of(json!({"projects": {"/other": {"mcpServers": {"x": {}}}}})),
            none
        );
    }

    #[test]
    fn a_member_that_is_not_an_object_empties_its_own_scope_only() {
        let user = vec!["u".to_owned()];
        let local = vec!["l".to_owned()];
        assert_eq!(
            saved_of(json!({"mcpServers": [], "projects": {"/ws": {"mcpServers": {"l": {}}}}})),
            (Vec::new(), local)
        );
        for projects in [
            json!("text"),
            json!({"/ws": 1}),
            json!({"/ws": {"mcpServers": "text"}}),
        ] {
            assert_eq!(
                saved_of(json!({"mcpServers": {"u": {}}, "projects": projects})),
                (user.clone(), Vec::new())
            );
        }
    }
}
