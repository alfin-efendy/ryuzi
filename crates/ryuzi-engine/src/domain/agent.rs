//! The agents a mention can name and print mode's Agent tool can start: the user's and the
//! project's own, each with a name and a description, as the comparator loads its agent files
//! (fixtures/discovery/agent-mentions-120x40.json, fixtures/background/
//! subagent-custom-print.json).

use std::collections::HashSet;

use serde_json::Value;

use super::permission::{DeclaredMode, Kind, McpServer, Rule};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    User,
    Project,
    Plugin,
    /// A definition `--agents` gives.
    Flag,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tools {
    All,
    Only(Vec<String>),
    /// No readable entries. Unlike an explicitly empty list, this refuses launch.
    Invalid(String),
}

/// A tool server the `mcpServers` of a definition names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolServer {
    /// One the Session has, by its name.
    Named(String),
    /// The definition's own, which runs while a sub-agent of the type does: its name, and its
    /// declaration as `--mcp-config` takes one.
    Own(String, Value),
}

pub fn tool_name(entry: &str) -> &str {
    entry.split_once('(').map_or(entry, |(name, _)| name).trim()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub tools: Tools,
    pub disallowed_tools: Vec<String>,
    pub source: Source,
    /// The members only a `--agents` definition carries, boxed to keep an agent small.
    pub definition: Box<Definition>,
}

/// What a definition sets besides its prompt and tools. The observer members are an agent
/// file's and a `--agents` definition's (fixtures/background/observer-print.json). The others
/// only a `--agents` definition carries: its Model and effort, kept as written, and the
/// isolation and background members a call of its type takes as its own
/// (fixtures/background/agent-options-print.json, m-isolation and m-background).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Definition {
    pub model: Option<String>,
    pub effort: Option<String>,
    pub isolation: Option<String>,
    pub background: bool,
    /// The permission mode it names, which its sub-agents run in where the mode of the
    /// conversation that starts them lets it ([`DeclaredMode::within`]).
    pub permission_mode: Option<DeclaredMode>,
    /// The skills its sub-agents start with, in its order (agent-options-print.json, m2-skills).
    pub skills: Vec<String>,
    /// The tool servers whose tools its sub-agents have beside those its list names
    /// (fixtures/background/agent-mcp-servers-print.json).
    pub servers: Vec<ToolServer>,
    /// Whether it has hooks, which Ryuzi refuses a call of its type for until it runs them.
    pub hooks: bool,
    /// `observer`: the agent types that watch a conversation of this type, separated by commas.
    pub observer: Option<String>,
    /// `observerMessage`: what follows each digest its observers are sent.
    pub observer_message: Option<String>,
    /// `observeSubagents` false: its sub-agents are not watched with it, or, as an observer, it
    /// stays on the agents that declare it.
    pub skips_subagents: bool,
    /// `observeToolResults` false: as an observer, its digests hold no tool results.
    pub skips_results: bool,
}

impl Agent {
    /// The text the @ list shows, matches and puts in the draft for the agent.
    pub fn label(&self) -> String {
        format!("{} (agent)", self.name)
    }

    pub fn disallows(&self, tool: &str) -> bool {
        self.disallowed_tools
            .iter()
            .any(|entry| tool_name(entry) == tool)
    }

    /// Whether `disallowedTools` takes the tool `tool` of `server` away, by its name, the server's
    /// or a pattern of either, as a deny rule does (fixtures/background/
    /// agent-mcp-servers-print.json, inline-disallowed, session-disallowed and
    /// session-disallowed-star).
    pub fn disallows_of(&self, tool: &str, server: McpServer<'_>) -> bool {
        let entries = self.disallowed_tools.iter().map(|entry| tool_name(entry));
        let mut rules = entries
            .filter(|entry| entry.starts_with("mcp__"))
            .filter_map(Rule::parse);
        rules.any(|rule| rule.covers(tool, Some(server), Kind::Deny))
    }

    /// List entries as written, even unknown tools. The comparator lists an explicitly
    /// empty declaration like an absent one (fixtures/background/subagent-custom-print.json).
    pub fn tools_text(&self) -> String {
        match &self.tools {
            Tools::Invalid(_) => "None".to_owned(),
            Tools::Only(tools) if !tools.is_empty() => {
                let kept: Vec<_> = tools
                    .iter()
                    .filter(|entry| !self.disallows(tool_name(entry)))
                    .map(String::as_str)
                    .collect();
                if kept.is_empty() {
                    "None".to_owned()
                } else {
                    kept.join(", ")
                }
            }
            _ if self.disallowed_tools.is_empty() => "All tools".to_owned(),
            _ => format!("All tools except {}", self.disallowed_tools.join(", ")),
        }
    }
}

/// A name as an agent type is looked up when no type has exactly that name: in lower case,
/// without whitespace, underscores and dashes, so that `Probe_Agent` finds `probe-agent`.
pub fn normalized(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '_' | '-' | '\u{2010}'..='\u{2015}'))
        .flat_map(char::to_lowercase)
        .collect()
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

#[cfg(any(test, feature = "testing"))]
pub fn agent(name: &str, description: &str) -> Agent {
    Agent {
        name: name.into(),
        description: description.into(),
        instructions: String::new(),
        tools: Tools::All,
        disallowed_tools: Vec::new(),
        source: Source::User,
        definition: Default::default(),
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

    #[test]
    fn a_looked_up_name_ignores_case_whitespace_underscores_and_dashes() {
        for name in [
            "Probe_Agent",
            "probe agent",
            "PROBE-AGENT",
            "probe\u{2011}agent",
        ] {
            assert_eq!(normalized(name), normalized("probe-agent"), "{name}");
        }
        assert_eq!(normalized("probe-agent"), "probeagent");
        assert_ne!(normalized("probe.agent"), "probeagent");
    }

    #[test]
    fn the_listed_tools_are_the_declared_entries_or_all_tools() {
        let tools = |tools: Option<&[&str]>| {
            let mut agent = agent("helper", "Help");
            if let Some(tools) = tools {
                agent.tools = Tools::Only(tools.iter().map(|tool| tool.to_string()).collect());
            }
            agent.tools_text()
        };
        assert_eq!(tools(None), "All tools");
        assert_eq!(tools(Some(&[])), "All tools");
        assert_eq!(
            tools(Some(&["Grep", "Bogus", "Bash(git *)"])),
            "Grep, Bogus, Bash(git *)"
        );
    }
}
