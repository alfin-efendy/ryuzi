//! User and project agents: Markdown files in the profile's `agents` folder (ADR 0004) and in
//! `.ryuzi/agents` in the Workspace and each folder above it up to the repository root
//! (ADR 0005), read as the comparator reads its own agent folders
//! (fixtures/discovery/agent-mentions-120x40.json). A file whose front matter lacks a name or a
//! description holds no agent. Print mode's Agent tool starts these agents
//! (fixtures/background/subagent-custom-print.json).

use std::fs;
use std::path::{Path, PathBuf};

use super::{files, front_matter, profile};
use crate::domain::agent::{Agent, Source, Tools};

/// The user's agents.
pub fn user() -> Vec<Agent> {
    user_folder().map_or_else(Vec::new, |folder| read_folder(&folder, Source::User))
}

/// The project's agents for `workspace`: its own folder first, then those above it up to the
/// repository root.
pub fn project(workspace: &Path) -> Vec<Agent> {
    files::project_folders(workspace, "agents")
        .iter()
        .flat_map(|folder| read_folder(folder, Source::Project))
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

pub(super) fn read_folder(folder: &Path, source: Source) -> Vec<Agent> {
    files::markdown_files(folder)
        .iter()
        .filter_map(|(_, path)| agent(&fs::read_to_string(path).ok()?, source))
        .collect()
}

/// The instructions start at offset zero of the system block and lose the final newline
/// (fixtures/background/subagent-custom-print.json, request 2). A tools list that holds `*`
/// starts with the usual child tools before exclusions.
fn agent(text: &str, source: Source) -> Option<Agent> {
    let text = text.replace("\r\n", "\n");
    let front = front_matter::parse(&text);
    let field = |key| front.get(key).filter(|value| !value.is_empty());
    let tools = match front.agent_list("tools") {
        None => Tools::All,
        Some(Ok(entries)) if entries.iter().any(|entry| entry == "*") => Tools::All,
        Some(Ok(entries)) => Tools::Only(entries),
        Some(Err(text)) => Tools::Invalid(text),
    };
    let (tools, disallowed_tools) = match front.agent_list("disallowedTools") {
        None => (tools, Vec::new()),
        Some(Ok(entries)) => (tools, entries),
        Some(Err(text)) => (Tools::Invalid(text), Vec::new()),
    };
    Some(Agent {
        name: field("name")?.to_owned(),
        description: field("description")?.to_owned(),
        instructions: front.body.trim().to_owned(),
        tools,
        disallowed_tools,
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(text: &str) -> Option<Agent> {
        super::agent(text, Source::User)
    }

    #[test]
    fn probe_agent_keeps_the_recorded_instructions_and_tools() {
        // fixtures/background/subagent-custom-print.json, contributions and request 2.
        let text = "---\nname: probe-agent\ndescription: PROBE_AGENT_DESC\ntools: Read\n\
                    ---\nPROBE_AGENT_BODY\n";
        let probe = super::agent(text, Source::Project).unwrap();
        assert_eq!(probe.name, "probe-agent");
        assert_eq!(probe.description, "PROBE_AGENT_DESC");
        assert_eq!(probe.instructions, "PROBE_AGENT_BODY");
        assert_eq!(probe.tools, Tools::Only(vec!["Read".into()]));
    }

    #[test]
    fn reader_keeps_the_recorded_instructions_and_tools() {
        // fixtures/background/subagent-tools-print.json, pm-agent-custom-tools.
        let text = "---\nname: reader\ndescription: READER_AGENT_DESC\ntools: Read\n\
                    ---\nREADER_AGENT_BODY\n";
        let reader = super::agent(text, Source::Project).unwrap();
        assert_eq!(reader.name, "reader");
        assert_eq!(reader.description, "READER_AGENT_DESC");
        assert_eq!(reader.instructions, "READER_AGENT_BODY");
        assert_eq!(reader.tools, Tools::Only(vec!["Read".into()]));
    }

    #[test]
    fn a_file_without_tools_leaves_the_user_agent_unrestricted() {
        let user = agent("---\nname: helper\ndescription: Help\n---\nHelp out.\n").unwrap();
        assert_eq!(user.tools, Tools::All);
        assert_eq!(user.source, Source::User);
        assert_eq!(user.instructions, "Help out.");
    }

    fn tools(value: &str) -> Option<Vec<String>> {
        let text = format!("---\nname: helper\ndescription: Help\ntools:{value}\n---\nHelp out.");
        match agent(&text).unwrap().tools {
            Tools::All => None,
            Tools::Only(tools) => Some(tools),
            Tools::Invalid(_) => panic!("invalid list: {value}"),
        }
    }

    #[test]
    fn tools_on_one_line_keep_their_order() {
        assert_eq!(tools(" Read, Grep,Glob").unwrap(), ["Read", "Grep", "Glob"]);
    }

    #[test]
    fn tools_in_a_yaml_list_keep_their_order() {
        assert_eq!(tools("\n  - Read\n  - 'Grep'").unwrap(), ["Read", "Grep"]);
        assert_eq!(tools(" [Read, Grep]").unwrap(), ["Read", "Grep"]);
    }

    #[test]
    fn a_star_among_the_tools_leaves_the_agent_unrestricted() {
        for value in [" \"*\"", " Read, \"*\"", "\n  - Read\n  - '*'"] {
            assert_eq!(tools(value), None, "{value:?}");
        }
        assert_eq!(tools(" Bash(git *)").unwrap(), ["Bash(git *)"]);
    }

    #[test]
    fn a_doubled_tools_key_declares_what_its_first_field_holds() {
        assert_eq!(tools(" Read\ntools: \"*\"").unwrap(), ["Read"]);
        assert_eq!(tools(" \"*\"\ntools: Read"), None);
    }

    #[test]
    fn unreadable_entries_leave_only_readable_tools() {
        assert_eq!(tools(""), Some(vec![]));
        assert_eq!(tools(" [Read, Grep").unwrap(), ["Read", "Grep"]);
        assert_eq!(tools("\n  - Read\n  - name: Grep").unwrap(), ["Read"]);
        assert_eq!(tools("\n- Read\n- Bash(a))\n- *").unwrap(), ["Read"]);
        assert_eq!(tools(" [Read, 'x, Write, y', *]").unwrap(), ["Read"]);
        let text = "---\nname: helper\ndescription: Help\ntools: {name: Read}\n---\n";
        assert!(matches!(agent(text).unwrap().tools, Tools::Invalid(_)));
    }

    #[test]
    fn instructions_lose_only_outer_whitespace_after_normalizing_line_endings() {
        let text = "---\nname: helper\ndescription: Help\n---\n\n  First.\n\n  Next.  \n\n\n";
        let helper = agent(&text.replace('\n', "\r\n")).unwrap();
        assert_eq!(helper.instructions, "First.\n\n  Next.");
    }

    #[test]
    fn a_project_agent_keeps_its_own_instructions_tools_and_source_when_merged() {
        let scratch = profile::tests::Scratch::new("agent-source");
        let folder = scratch.0.join(".ryuzi/agents");
        fs::create_dir_all(&folder).unwrap();
        let header = "---\nname: shared-agent\ndescription: Shared agent\n";
        let user = agent(&format!("{header}---\nUser copy.")).unwrap();
        fs::write(
            folder.join("shared-agent.md"),
            format!("{header}tools: Read\n---\nProject copy."),
        )
        .unwrap();
        let agents = crate::domain::agent::merged(vec![user], project(&scratch.0));
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].source, Source::Project);
        assert_eq!(agents[0].instructions, "Project copy.");
        assert_eq!(agents[0].tools, Tools::Only(vec!["Read".to_owned()]));
    }

    #[test]
    fn an_agent_needs_a_name_and_a_description() {
        let probe =
            "---\nname: probe-agent\ndescription: Probe agent for mention tests\n---\nHi.\n";
        assert_eq!(
            agent(probe),
            Some(Agent {
                name: "probe-agent".into(),
                description: "Probe agent for mention tests".into(),
                instructions: "Hi.".into(),
                tools: Tools::All,
                disallowed_tools: Vec::new(),
                source: Source::User,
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
