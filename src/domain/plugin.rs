//! Plugins (ADR 0046): a folder with a manifest, `.ryuzi-plugin/plugin.json`, whose commands,
//! skills and agents a launch registers under the plugin's name, from a `--plugin-dir` option or
//! from a marketplace it was installed from; which settings file enables it; why one fails to
//! load; and which hooks and MCP servers an untrusted Workspace's own settings withhold in print
//! mode (ADR 0052). Reading a plugin runs none of its code
//! (fixtures/extensions/plugin-dir-print.json, plugin-dir-120x40.json,
//! enabled-plugins-and-disable-all-hooks-print.json).

use std::path::PathBuf;

use super::agent::Agent;
use super::command::{Command, Origin};

/// Where a plugin comes from, which names its key: `{name}@inline` or `{name}@{market}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A `--plugin-dir` option.
    Inline,
    /// The marketplace of this name.
    Market(String),
}

impl Source {
    /// What follows '@' in the key of a plugin from here.
    pub fn suffix(&self) -> &str {
        match self {
            Source::Inline => "inline",
            Source::Market(market) => market,
        }
    }
}

/// The settings file an `enabledPlugins` value comes from, and the scope a plugin is installed at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    User,
    Project,
    Local,
}

impl Scope {
    pub fn name(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Project => "project",
            Scope::Local => "local",
        }
    }
}

/// A plugin a launch loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub name: String,
    pub source: Source,
    /// The folder it is read from: the `--plugin-dir` folder, or the plugin's folder in a
    /// directory marketplace.
    pub root: PathBuf,
    pub version: Option<String>,
    /// Its commands and skills, as the menu lists them.
    pub commands: Vec<Command>,
    pub agents: Vec<Agent>,
    /// The hook commands and the MCP servers it declares.
    pub hooks: usize,
    pub servers: usize,
    /// The settings file whose `enabledPlugins` value enables it, if one does.
    pub enabled_by: Option<Scope>,
}

impl Plugin {
    pub fn key(&self) -> String {
        format!("{}@{}", self.name, self.source.suffix())
    }

    /// The name of its folder in the profile's `plugins/data`.
    pub fn data_folder(&self) -> String {
        format!("{}-{}", self.name, self.source.suffix())
    }

    /// Whether print mode withholds its hooks and MCP servers (ADR 0052): the Workspace is not
    /// trusted and only its own project or local settings file enables the plugin. A
    /// `--plugin-dir` plugin comes from the command line, and a value in the user's file is the
    /// user's own.
    pub fn withheld(&self, trusted: bool) -> bool {
        !trusted
            && self.source != Source::Inline
            && matches!(self.enabled_by, Some(Scope::Project | Scope::Local))
    }
}

/// A plugin that did not load, as system/init's plugin_errors reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// `inline[{i}]` for the i-th `--plugin-dir` option, or the plugin's key.
    pub plugin: String,
    pub message: String,
    pub path: PathBuf,
}

impl Failure {
    /// A manifest that is not valid JSON, named by its folder `name`, with the parser's `detail`.
    pub fn corrupt_manifest(
        plugin: String,
        name: &str,
        manifest: &str,
        detail: &str,
        root: PathBuf,
    ) -> Failure {
        Failure {
            plugin,
            message: format!(
                "Failed to load plugin: Plugin {name} has a corrupt manifest file at {manifest}. \
                 JSON parse error: JSON Parse error: {detail}"
            ),
            path: root,
        }
    }
}

/// What a launch loaded: its plugins, in the order of the options and then of the installed
/// records, and the failures.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    pub plugins: Vec<Plugin>,
    pub failures: Vec<Failure>,
}

impl Inventory {
    /// The commands and skills of every plugin.
    pub fn commands(&self) -> Vec<Command> {
        self.plugins
            .iter()
            .flat_map(|plugin| plugin.commands.iter().cloned())
            .collect()
    }

    pub fn agents(&self) -> Vec<Agent> {
        self.plugins
            .iter()
            .flat_map(|plugin| plugin.agents.iter().cloned())
            .collect()
    }
}

/// The `enabledPlugins` value that decides `key`, with the file it comes from: the local file's,
/// else the project file's, else the user file's. `values` holds each file's entries.
pub fn deciding(values: &[(Scope, Vec<(String, bool)>)], key: &str) -> Option<(Scope, bool)> {
    [Scope::Local, Scope::Project, Scope::User]
        .into_iter()
        .find_map(|scope| {
            let (_, entries) = values.iter().find(|(file, _)| *file == scope)?;
            let (_, value) = entries.iter().find(|(name, _)| name == key)?;
            Some((scope, *value))
        })
}

/// A plugin's command `name` (subfolders joined with ':'), named and described as the menu lists
/// it: `{plugin}:{name}`, `({plugin}) {description}`.
pub fn command(plugin: &str, command: Command) -> Command {
    Command {
        name: format!("{plugin}:{}", command.name),
        description: format!("({plugin}) {}", command.description),
        origin: Origin::Plugin,
        ..command
    }
}

/// A plugin's skill `name`: a command named `{plugin}:{name}` that its own name also calls up.
pub fn skill(plugin: &str, name: &str, description: &str) -> Command {
    Command {
        name: format!("{plugin}:{name}"),
        description: format!("({plugin}) {description}"),
        aliases: vec![name.to_owned()],
        hint: None,
        origin: Origin::Plugin,
        fullscreen_only: false,
    }
}

/// A plugin's agent, named `{plugin}:{name}`.
pub fn agent(plugin: &str, agent: Agent) -> Agent {
    Agent {
        name: format!("{plugin}:{}", agent.name),
        ..agent
    }
}

/// JavaScriptCore's words for why `text` is not JSON, from where a stricter reader stopped: byte
/// `at`, `eof` when the text ended first. Where an object expects a property name the engine
/// says so, whatever stands there (measured: `{ "name": "c10-plugin", ` and its end); at another
/// end of the text and at another token, its other two messages (static knowledge, unmeasured).
pub fn parse_error_detail(text: &str, at: usize, eof: bool) -> String {
    let at = at.min(text.len());
    let mut open = Vec::new();
    let mut last = None;
    let mut in_string = false;
    let mut escaped = false;
    for c in text[..at].chars() {
        if in_string {
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' | '[' => open.push(c),
            '}' | ']' => {
                open.pop();
            }
            _ => {}
        }
        if !c.is_whitespace() {
            last = Some(c);
        }
    }
    let wants_name = open.last() == Some(&'{') && matches!(last, Some('{' | ','));
    if wants_name && !in_string {
        return "Property name must be a string literal".into();
    }
    if eof {
        return "Unexpected EOF".into();
    }
    match text[at..].chars().next() {
        Some(token) => format!("Unrecognized token '{token}'"),
        None => "Unexpected EOF".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_file_with_a_value_decides() {
        let key = "c10-plugin@c10-market";
        let values = |user: Option<bool>, project: Option<bool>, local: Option<bool>| {
            [
                (Scope::User, user),
                (Scope::Project, project),
                (Scope::Local, local),
            ]
            .into_iter()
            .map(|(scope, value)| {
                let entries = value.map(|on| (key.to_owned(), on)).into_iter().collect();
                (scope, entries)
            })
            .collect::<Vec<_>>()
        };
        assert_eq!(
            deciding(&values(Some(true), None, None), key),
            Some((Scope::User, true))
        );
        assert_eq!(
            deciding(&values(Some(true), Some(false), None), key),
            Some((Scope::Project, false))
        );
        assert_eq!(
            deciding(&values(None, Some(true), None), key),
            Some((Scope::Project, true))
        );
        assert_eq!(
            deciding(&values(Some(false), Some(false), Some(true)), key),
            Some((Scope::Local, true))
        );
        assert_eq!(deciding(&values(None, None, None), key), None);
        assert_eq!(
            deciding(&values(Some(true), None, None), "other@inline"),
            None
        );
    }

    #[test]
    fn a_property_name_where_an_object_expects_one() {
        // plugin-dir-print.json's invalid manifest, which ends after the comma.
        let text = "{ \"name\": \"c10-plugin\", \n";
        assert_eq!(
            parse_error_detail(text, text.len(), true),
            "Property name must be a string literal"
        );
        assert_eq!(
            parse_error_detail("{ 1: 2 }", 2, false),
            "Property name must be a string literal"
        );
        assert_eq!(parse_error_detail("{\"a\": ", 6, true), "Unexpected EOF");
        assert_eq!(
            parse_error_detail("[1, }", 4, false),
            "Unrecognized token '}'"
        );
        assert_eq!(parse_error_detail("{\"a,{\": ", 8, true), "Unexpected EOF");
    }

    #[test]
    fn only_a_workspace_file_withholds_a_marketplace_plugin() {
        let plugin = |source: Source, enabled_by| Plugin {
            name: "p".into(),
            source,
            root: PathBuf::new(),
            version: None,
            commands: Vec::new(),
            agents: Vec::new(),
            hooks: 1,
            servers: 0,
            enabled_by,
        };
        let market = || Source::Market("m".into());
        assert!(plugin(market(), Some(Scope::Project)).withheld(false));
        assert!(plugin(market(), Some(Scope::Local)).withheld(false));
        assert!(!plugin(market(), Some(Scope::Project)).withheld(true));
        assert!(!plugin(market(), Some(Scope::User)).withheld(false));
        assert!(!plugin(Source::Inline, Some(Scope::Project)).withheld(false));
        assert_eq!(plugin(market(), None).key(), "p@m");
        assert_eq!(plugin(Source::Inline, None).data_folder(), "p-inline");
    }
}
