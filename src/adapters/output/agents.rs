//! User and project agents: Markdown files in the profile's `agents` folder (ADR 0004) and in
//! `.ryuzi/agents` in the Workspace and each folder above it up to the repository root
//! (ADR 0005), read as the comparator reads its own agent folders
//! (fixtures/discovery/agent-mentions-120x40.json). A file whose front matter lacks a name or a
//! description holds no agent.

use std::fs;
use std::path::{Path, PathBuf};

use super::{files, front_matter, profile};
use crate::domain::agent::Agent;

/// The user's agents.
pub fn user() -> Vec<Agent> {
    user_folder().map_or_else(Vec::new, |folder| read_folder(&folder))
}

/// The project's agents for `workspace`: its own folder first, then those above it up to the
/// repository root.
pub fn project(workspace: &Path) -> Vec<Agent> {
    files::project_folders(workspace, "agents")
        .iter()
        .flat_map(|folder| read_folder(folder))
        .collect()
}

/// Every Markdown file in the folders the user's and the project's agents are read from, those
/// that hold no agent included.
pub fn files(workspace: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for folder in user_folder()
        .into_iter()
        .chain(files::project_folders(workspace, "agents"))
    {
        walk(&folder, &mut found);
    }
    found
}

fn user_folder() -> Option<PathBuf> {
    profile::profile_dir().map(|dir| dir.join("agents"))
}

fn read_folder(folder: &Path) -> Vec<Agent> {
    let mut found = Vec::new();
    walk(folder, &mut found);
    found
        .iter()
        .filter_map(|path| agent(&fs::read_to_string(path).ok()?))
        .collect()
}

/// The Markdown files in `folder` and its subfolders.
fn walk(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            found.push(path);
        }
    }
}

/// The agent a file's text holds: the name and the description of its front matter.
fn agent(text: &str) -> Option<Agent> {
    let text = text.replace("\r\n", "\n");
    let front = front_matter::parse(&text);
    let field = |key| front.get(key).filter(|value| !value.is_empty());
    Some(Agent {
        name: field("name")?.to_owned(),
        description: field("description")?.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_needs_a_name_and_a_description() {
        let probe =
            "---\nname: probe-agent\ndescription: Probe agent for mention tests\n---\nHi.\n";
        assert_eq!(
            agent(probe),
            Some(Agent {
                name: "probe-agent".into(),
                description: "Probe agent for mention tests".into(),
            })
        );
        assert_eq!(agent("---\nname: no-description-agent\n---\nHi.\n"), None);
        assert_eq!(agent("---\ndescription: Nameless\n---\nHi.\n"), None);
        assert_eq!(agent("Just a body.\n"), None);
    }
}
