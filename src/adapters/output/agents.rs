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
    user_folder()
        .into_iter()
        .chain(files::project_folders(workspace, "agents"))
        .flat_map(|folder| files::markdown_files(&folder))
        .map(|(_, path)| path)
        .collect()
}

fn user_folder() -> Option<PathBuf> {
    profile::profile_dir().map(|dir| dir.join("agents"))
}

pub(super) fn read_folder(folder: &Path) -> Vec<Agent> {
    files::markdown_files(folder)
        .iter()
        .filter_map(|(_, path)| agent(&fs::read_to_string(path).ok()?))
        .collect()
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

    #[test]
    fn an_agent_needs_its_keys_at_the_top_level() {
        // fixtures/discovery/front-matter-nesting-120x40.json, the agent files: rows for
        // fma-allindented, fma-both and fma-top only.
        let named = |text: &str| agent(text).map(|agent| (agent.name, agent.description));
        let pair = |name: &str, description: &str| Some((name.into(), description.into()));
        let prompt = "---\nYou are a probe agent.\n";
        let file = |front: &str| format!("---\n{front}{prompt}");
        assert_eq!(
            named(&file(
                "name: fma-nested\nmetadata:\n  description: Nested agent description\n"
            )),
            None
        );
        assert_eq!(
            named(&file(
                "name: fma-indented\n  description: Indented agent description\n"
            )),
            None
        );
        assert_eq!(
            named(&file(
                "  name: fma-allindented\n  description: All-indented agent description\n"
            )),
            pair("fma-allindented", "All-indented agent description")
        );
        assert_eq!(
            named(&file("name: fma-both\ndescription: Top-level agent description\nmetadata:\n  description: Nested agent description too\n")),
            pair("fma-both", "Top-level agent description")
        );
        assert_eq!(
            named(&file(
                "name: fma-tab\n\tdescription: Tab indented agent description\n"
            )),
            None
        );
        assert_eq!(
            named(&file(
                "name: fma-top\ndescription: Plain agent description\n"
            )),
            pair("fma-top", "Plain agent description")
        );
    }
}
