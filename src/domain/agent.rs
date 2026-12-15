//! The agents a mention can name: the user's and the project's own, each with a name and a
//! description, as the comparator loads its agent files (fixtures/discovery/
//! agent-mentions-120x40.json). Ryuzi's built-in agents wait for M6.

use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    User,
    Project,
    Plugin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    pub description: String,
    pub instructions: String,
    /// No declaration leaves tools unrestricted. An empty list permits none.
    pub tools: Option<Vec<String>>,
    pub source: Source,
}

impl Agent {
    /// The text the @ list shows, matches and puts in the draft for the agent.
    pub fn label(&self) -> String {
        format!("{} (agent)", self.name)
    }
}

/// The agents a launch offers: the project's, and the user's whose name no project agent has,
/// in the order of their names, ignoring case.
pub fn merged(user: Vec<Agent>, project: Vec<Agent>) -> Vec<Agent> {
    let mut names = HashSet::new();
    let mut agents: Vec<Agent> = project
        .into_iter()
        .chain(user)
        .filter(|agent| names.insert(agent.name.clone()))
        .collect();
    agents.sort_by_key(|agent| agent.name.to_lowercase());
    agents
}

#[cfg(test)]
pub fn agent(name: &str, description: &str) -> Agent {
    Agent {
        name: name.into(),
        description: description.into(),
        instructions: String::new(),
        tools: None,
        source: Source::User,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_agent_hides_the_users_of_its_name_and_names_sort_ignoring_case() {
        let user = vec![
            agent("shared-agent", "Shared agent (user copy)"),
            agent("probe-user-agent", "Probe user agent"),
            agent("Zeta", "Last"),
        ];
        let project = vec![
            agent("shared-agent", "Shared agent (project copy)"),
            agent("alpha", "First"),
        ];
        let merged = merged(user, project);
        let names: Vec<&str> = merged.iter().map(|agent| agent.name.as_str()).collect();
        assert_eq!(names, ["alpha", "probe-user-agent", "shared-agent", "Zeta"]);
        assert_eq!(merged[2].description, "Shared agent (project copy)");
        assert_eq!(merged[2].label(), "shared-agent (agent)");
    }
}
