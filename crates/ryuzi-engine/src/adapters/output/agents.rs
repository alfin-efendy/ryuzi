//! User and project agents: Markdown files in the profile's `agents` folder (ADR 0004) and in
//! `.ryuzi/agents` in the Workspace and each folder above it up to the repository root
//! (ADR 0005), read as the comparator reads its own agent folders
//! (fixtures/discovery/agent-mentions-120x40.json). A file whose front matter lacks a name or a
//! description holds no agent. Print mode's Agent tool starts these agents
//! (fixtures/background/subagent-custom-print.json). The definitions of `--agents` are read
//! here too (fixtures/background/agent-options-print.json).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::{files, front_matter, mcp, profile, safe_mode};
use crate::domain::agent::{Agent, Definition, Source, ToolServer, Tools};
use crate::domain::permission::DeclaredMode;

/// The user's agents.
pub fn user() -> Vec<Agent> {
    user_folder().map_or_else(Vec::new, |folder| read_folder(&folder, Source::User))
}

/// The project's agents for `workspace`: its own folder first, then those above it up to the
/// repository root.
pub fn project(workspace: &Path) -> Vec<Agent> {
    in_folders(&project_folders(workspace))
}

/// The folders [`project`] reads for `workspace`, as the repositories around it are now; none in
/// safe mode.
pub fn project_folders(workspace: &Path) -> Vec<PathBuf> {
    if safe_mode::on() {
        return Vec::new();
    }
    files::project_folders(workspace, "agents")
}

/// The project's agents in `folders`, nearest first.
pub fn in_folders(folders: &[PathBuf]) -> Vec<Agent> {
    let read = |folder: &PathBuf| read_folder(folder, Source::Project);
    folders.iter().flat_map(read).collect()
}

/// Every Markdown file in the folders the user's and the project's agents are read from, those
/// that hold no agent included.
pub fn files(workspace: &Path) -> Vec<PathBuf> {
    user_folder()
        .into_iter()
        .chain(project_folders(workspace))
        .flat_map(|folder| files::markdown_files(&folder))
        .map(|(_, path)| path)
        .collect()
}

/// The folder of the user's agents; none in safe mode.
fn user_folder() -> Option<PathBuf> {
    profile::profile_dir()
        .filter(|_| !safe_mode::on())
        .map(|dir| dir.join("agents"))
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
    // A plugin's agent keeps only observeToolResults of the observer members, as the comparator
    // reads it (chunk-a99e5qr0.js, the members it ignores for plugin agents).
    let text = |key| {
        let value = field(key).filter(|value| !value.trim().is_empty());
        value
            .filter(|_| source != Source::Plugin)
            .map(str::to_owned)
    };
    let off = |key| field(key) == Some("false");
    // Its type's own Model, effort and isolation, a plugin's agent's too.
    let own = |key| {
        let value = field(key).map(str::trim).filter(|value| !value.is_empty());
        value.map(str::to_owned)
    };
    let known = |isolation: &String| matches!(isolation.as_str(), "worktree" | "remote");
    Some(Agent {
        name: field("name")?.to_owned(),
        description: field("description")?.to_owned(),
        instructions: front.body.trim().to_owned(),
        tools,
        disallowed_tools,
        source,
        definition: Box::new(Definition {
            model: own("model"),
            effort: own("effort"),
            isolation: own("isolation").filter(known),
            observer: text("observer"),
            observer_message: text("observerMessage"),
            skips_subagents: source != Source::Plugin && off("observeSubagents"),
            skips_results: off("observeToolResults"),
            ..Definition::default()
        }),
    })
}

/// The definitions `--agents` gives: `value` itself when it is a JSON object, or else the file
/// at that path, relative to `workspace` (fixtures/background/agent-options-print.json,
/// def-json and def-file). Otherwise the whole text the launch ends with on stderr: the file
/// is missing, or its text or `value` is no valid set of definitions (file-missing, json-bad,
/// file-bad, schema-bad). Safe mode reads neither (fixtures/settings/safe-mode-print.json,
/// bad-agents).
pub fn from_option(value: &str, workspace: &Path) -> Result<Vec<Agent>, String> {
    if safe_mode::on() {
        return Ok(Vec::new());
    }
    if value.trim_start().starts_with('{') {
        return definitions(value).map_err(|error| invalid(&error, None));
    }
    let path = workspace.join(value);
    let text = fs::read_to_string(&path).map_err(|_| {
        format!(
            "Error: --agents file not found: {} (a value that is not a JSON object is read as a file path)",
            path.display()
        )
    })?;
    definitions(&text).map_err(|error| invalid(&error, Some(&path)))
}

fn invalid(error: &str, path: Option<&Path>) -> String {
    let read = path.map_or_else(String::new, |path| {
        format!("\n(read from {})", path.display())
    });
    format!("Error: Invalid --agents configuration:\n{error}{read}")
}

/// The JSON type of `value` as the comparator's schema check names it; `undefined` for none.
fn received(value: Option<&Value>) -> &'static str {
    match value {
        None => "undefined",
        Some(Value::Null) => "null",
        Some(Value::Bool(_)) => "boolean",
        Some(Value::Number(_)) => "number",
        Some(Value::String(_)) => "string",
        Some(Value::Array(_)) => "array",
        Some(Value::Object(_)) => "object",
    }
}

/// The agents of a JSON object of definitions, or the lines that say what is wrong with it.
/// Each definition keeps its prompt whole, and its `model` and `effort` as written (AC3).
fn definitions(text: &str) -> Result<Vec<Agent>, String> {
    let value = crate::domain::plugin::json::parse(text)
        .map_err(|error| format!("invalid JSON: JSON Parse error: {error}"))?;
    let Value::Object(object) = value else {
        return Err(format!(
            "Invalid input: expected record, received {}",
            received(Some(&value))
        ));
    };
    let mut agents = Vec::new();
    let mut issues = Vec::new();
    for (name, definition) in &object {
        match definition {
            Value::Object(members) => match parse(name, members) {
                Ok(agent) => agents.push(agent),
                Err(more) => issues.extend(more),
            },
            other => issues.push(format!(
                "{name}: Invalid input: expected object, received {}",
                received(Some(other))
            )),
        }
    }
    match issues.is_empty() {
        true => Ok(agents),
        false => Err(issues.join("\n")),
    }
}

/// The members of definition `name`, each checked as the comparator's schema checks it.
struct Members<'a> {
    name: &'a str,
    members: &'a Map<String, Value>,
    issues: Vec<String>,
}

impl Members<'_> {
    fn issue(&mut self, member: &str, expected: &str, value: Option<&Value>) {
        let name = self.name;
        let received = received(value);
        (self.issues).push(format!(
            "{name}.{member}: Invalid input: expected {expected}, received {received}"
        ));
    }

    fn text(&mut self, member: &str, required: bool) -> Option<String> {
        match self.members.get(member) {
            Some(Value::String(text)) => Some(text.clone()),
            None if !required => None,
            value => {
                self.issue(member, "string", value);
                None
            }
        }
    }

    fn list(&mut self, member: &str) -> Option<Vec<String>> {
        match self.members.get(member) {
            None => None,
            Some(Value::Array(entries)) => {
                let mut list = Vec::new();
                for (index, entry) in entries.iter().enumerate() {
                    match entry {
                        Value::String(entry) => list.push(entry.clone()),
                        other => self.issue(&format!("{member}.{index}"), "string", Some(other)),
                    }
                }
                Some(list)
            }
            other => {
                self.issue(member, "array", other);
                None
            }
        }
    }

    /// The tool servers: names, and objects that hold one declaration under its name. One that
    /// holds another number of them is no server, but each must be a declaration
    /// (fixtures/background/agent-mcp-servers-print.json, the cases named schema).
    fn servers(&mut self, member: &str) -> Vec<ToolServer> {
        let entries = match self.members.get(member) {
            None => return Vec::new(),
            Some(Value::Array(entries)) => entries,
            other => {
                self.issue(member, "array", other);
                return Vec::new();
            }
        };
        let mut servers = Vec::new();
        for (index, entry) in entries.iter().enumerate() {
            match entry {
                Value::String(name) => servers.push(ToolServer::Named(name.clone())),
                Value::Object(own) if own.values().all(mcp::declares) => {
                    if let (1, Some((name, entry))) = (own.len(), own.iter().next()) {
                        servers.push(ToolServer::Own(name.clone(), entry.clone()));
                    }
                }
                _ => (self.issues).push(format!("{}.{member}.{index}: Invalid input", self.name)),
            }
        }
        servers
    }

    /// A permission mode (fixtures/background/agent-modes-print.json, schema).
    fn mode(&mut self, member: &str) -> Option<DeclaredMode> {
        let value = self.members.get(member)?;
        let mode = value.as_str().and_then(DeclaredMode::parse);
        if mode.is_none() {
            let name = self.name;
            self.issues.push(format!(
                "{name}.{member}: Invalid option: expected one of \
                 \"acceptEdits\"|\"auto\"|\"bypassPermissions\"|\"default\"|\"dontAsk\"|\"plan\""
            ));
        }
        mode
    }
}

fn parse(name: &str, members: &Map<String, Value>) -> Result<Agent, Vec<String>> {
    let mut checked = Members {
        name,
        members,
        issues: Vec::new(),
    };
    let description = checked.text("description", true);
    let tools = checked.list("tools");
    let disallowed = checked.list("disallowedTools");
    let prompt = checked.text("prompt", true);
    let model = checked.text("model", false);
    let permission_mode = checked.mode("permissionMode");
    let skills = checked.list("skills");
    let servers = checked.servers("mcpServers");
    let isolation = checked.text("isolation", false);
    let effort = match members.get("effort") {
        Some(Value::String(effort)) => Some(effort.clone()),
        Some(Value::Number(effort)) => Some(effort.to_string()),
        _ => None,
    };
    let background = members.get("background").and_then(Value::as_bool) == Some(true);
    let said = |member: &str| {
        let text = members.get(member).and_then(Value::as_str);
        text.filter(|text| !text.trim().is_empty())
            .map(str::to_owned)
    };
    let off = |member: &str| members.get(member).and_then(Value::as_bool) == Some(false);
    let observer = said("observer");
    let observer_message = said("observerMessage");
    let (skips_subagents, skips_results) = (off("observeSubagents"), off("observeToolResults"));
    let hooks = match members.get("hooks") {
        None | Some(Value::Null) => false,
        Some(Value::Object(events)) => !events.is_empty(),
        Some(_) => true,
    };
    match (description, prompt) {
        (Some(description), Some(instructions)) if checked.issues.is_empty() => Ok(Agent {
            name: name.to_owned(),
            description,
            instructions,
            tools: match tools {
                Some(entries) if !entries.iter().any(|entry| entry == "*") => Tools::Only(entries),
                _ => Tools::All,
            },
            disallowed_tools: disallowed.unwrap_or_default(),
            source: Source::Flag,
            definition: Box::new(Definition {
                model,
                effort,
                isolation,
                background,
                permission_mode,
                skills: skills.unwrap_or_default(),
                servers,
                hooks,
                observer,
                observer_message,
                skips_subagents,
                skips_results,
            }),
        }),
        _ => Err(checked.issues),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapters::output::profile::tests::Scratch;

    fn agent(text: &str) -> Option<Agent> {
        super::agent(text, Source::User)
    }

    /// The folders of a project are those it had when it was trusted: a repository that appears
    /// above it later adds none, and what changes in its own is read.
    #[test]
    fn the_folders_of_a_trusted_project_stay_while_their_files_change() {
        let scratch = Scratch::new("agents-trusted");
        let workspace = scratch.0.join("outer").join("ws");
        let put = |folder: &Path, name: &str| {
            let folder = folder.join(".ryuzi/agents");
            fs::create_dir_all(&folder).unwrap();
            let text = format!("---\nname: {name}\ndescription: Described\n---\nBody");
            fs::write(folder.join(format!("{name}.md")), text).unwrap();
        };
        put(&workspace, "own");
        put(&scratch.0.join("outer"), "alien");
        let trusted = project_folders(&workspace);
        fs::create_dir(scratch.0.join("outer/.git")).unwrap();
        put(&workspace, "late");
        let names = |agents: Vec<Agent>| {
            let mut names: Vec<_> = agents.into_iter().map(|agent| agent.name).collect();
            names.sort();
            names
        };
        assert_eq!(names(in_folders(&trusted)), ["late", "own"]);
        assert_eq!(names(project(&workspace)), ["alien", "late", "own"]);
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

    /// The Model, the effort and the isolation an agent file names are its type's (F12 R12 and
    /// R61); an isolation Ryuzi does not know is none.
    #[test]
    fn a_file_names_its_types_model_effort_and_isolation() {
        let file = |front: &str| {
            let text = format!(
                "---
name: helper
description: Help
{front}---
Help out.
"
            );
            *agent(&text).unwrap().definition
        };
        let chosen =
            |definition: Definition| (definition.model, definition.effort, definition.isolation);
        let some = |text: &str| Some(text.to_owned());
        assert_eq!(
            chosen(file(
                "model: haiku
effort: low
isolation: worktree
"
            )),
            (some("haiku"), some("low"), some("worktree"))
        );
        assert_eq!(
            chosen(file(
                "model: 
effort: 3
isolation: elsewhere
"
            )),
            (None, some("3"), None)
        );
        assert_eq!(
            chosen(file(
                "isolation: remote
"
            ))
            .2,
            some("remote")
        );
        assert_eq!(file(""), Definition::default());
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
                definition: Default::default(),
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

    /// AC3: a definition's model and effort are kept as written, beside its prompt and tools
    /// (fixtures/background/agent-options-print.json, main-model).
    #[test]
    fn a_definition_keeps_its_model_and_effort() {
        let json = r#"{"reviewer": {"description": "REVIEWER_DESC", "prompt": "One.\nTwo.",
            "tools": ["Read", "Grep", "Bash"], "disallowedTools": ["Bash"],
            "model": "haiku", "effort": "low"}}"#;
        let agents = from_option(json, Path::new(".")).unwrap();
        let [reviewer] = &agents[..] else {
            panic!("{agents:?}")
        };
        assert_eq!(reviewer.name, "reviewer");
        assert_eq!(reviewer.instructions, "One.\nTwo.");
        assert_eq!(
            reviewer.tools,
            Tools::Only(vec!["Read".into(), "Grep".into(), "Bash".into()])
        );
        assert_eq!(reviewer.disallowed_tools, ["Bash"]);
        assert_eq!(reviewer.source, Source::Flag);
        assert_eq!(reviewer.definition.model.as_deref(), Some("haiku"));
        assert_eq!(reviewer.definition.effort.as_deref(), Some("low"));
    }

    /// The observer members of an agent file and of a `--agents` definition
    /// (fixtures/background/observer-print.json, files.agents and the flag case). A blank value
    /// is none, and a plugin's agent keeps observeToolResults alone (chunk-a99e5qr0.js).
    #[test]
    fn an_agent_keeps_its_observer_members() {
        let file = "---\nname: a\ndescription: d\nobserver: w1, w2\nobserverMessage: Look\n\
                    observeSubagents: false\nobserveToolResults: false\n---\nBody.\n";
        let read = |source| super::agent(file, source).unwrap().definition;
        let mine = read(Source::Project);
        assert_eq!(mine.observer.as_deref(), Some("w1, w2"));
        assert_eq!(mine.observer_message.as_deref(), Some("Look"));
        assert!(mine.skips_subagents && mine.skips_results);
        let plugin = read(Source::Plugin);
        assert_eq!((&plugin.observer, &plugin.observer_message), (&None, &None));
        assert!(!plugin.skips_subagents && plugin.skips_results);
        let blank =
            agent("---\nname: a\ndescription: d\nobserver: \"  \"\nobserveSubagents: true\n---\n")
                .unwrap();
        assert_eq!(blank.definition.observer, None);
        assert!(!blank.definition.skips_subagents);

        let json = r#"{"flagged": {"description": "d", "prompt": "p", "observer": "flagwatch",
            "observerMessage": " ", "observeSubagents": false},
            "flagwatch": {"description": "d", "prompt": "p", "observeToolResults": false}}"#;
        let agents = from_option(json, Path::new(".")).unwrap();
        let named = |name: &str| {
            let found = agents.iter().find(|agent| agent.name == name).unwrap();
            found.definition.clone()
        };
        let flagged = named("flagged");
        assert_eq!(flagged.observer.as_deref(), Some("flagwatch"));
        assert_eq!(flagged.observer_message, None);
        assert!(flagged.skips_subagents && !flagged.skips_results);
        assert!(named("flagwatch").skips_results);
    }

    /// A definition's skills are a list of names, kept as written; anything else is refused as
    /// its tools are (chunk-ynsscqyk.js, read from source).
    #[test]
    fn a_definition_keeps_its_skills() {
        let read = |skills: &str| {
            let json = format!(
                r#"{{"reviewer": {{"description": "d", "prompt": "p", "skills": {skills}}}}}"#
            );
            from_option(&json, Path::new(".")).map(|agents| agents[0].definition.skills.clone())
        };
        let kept = read(r#"["one", "own:two", "one"]"#).unwrap();
        assert_eq!(kept, ["one", "own:two", "one"]);
        for (skills, issue) in [
            (
                r#""one""#,
                "skills: Invalid input: expected array, received string",
            ),
            (
                r#"["one", 2]"#,
                "skills.1: Invalid input: expected string, received number",
            ),
        ] {
            assert_eq!(
                read(skills).unwrap_err(),
                format!("Error: Invalid --agents configuration:\nreviewer.{issue}")
            );
        }
    }

    /// The recorded schema refusal of a definition without a prompt (schema-bad).
    #[test]
    fn a_definition_without_a_prompt_is_refused() {
        let json = r#"{"reviewer": {"description": "REVIEWER_DESC"}}"#;
        assert_eq!(
            from_option(json, Path::new(".")).unwrap_err(),
            "Error: Invalid --agents configuration:\n\
             reviewer.prompt: Invalid input: expected string, received undefined"
        );
    }
}
