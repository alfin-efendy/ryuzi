//! Plugins (ADR 0046): a folder with a manifest, `.ryuzi-plugin/plugin.json`, whose commands,
//! skills and agents a launch registers under the plugin's name, from a `--plugin-dir` option or
//! from a marketplace it was installed from; which settings files enable it; why one fails to
//! load; where an install keeps its copy; and which hooks and MCP servers an untrusted Workspace's
//! own settings withhold in print mode (ADR 0052). Reading a plugin runs none of its code
//! (fixtures/extensions/plugin-dir-print.json, plugin-dir-120x40.json,
//! enabled-plugins-and-disable-all-hooks-print.json).

pub mod command_source;
pub mod json;
pub mod market;
pub mod market_address;
pub mod market_source;
pub mod name;
pub mod remove;

use std::iter::Peekable;
use std::path::PathBuf;
use std::str::Chars;
use std::sync::Arc;

use unicode_segmentation::UnicodeSegmentation;

use super::agent::Agent;
use super::command::{Command, Origin};
use super::turn::{is_control_or_format, is_whitespace};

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
    /// The scope `name` names, in exactly its letters.
    pub fn parse(name: &str) -> Option<Scope> {
        [Scope::User, Scope::Project, Scope::Local]
            .into_iter()
            .find(|scope| scope.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Scope::User => "user",
            Scope::Project => "project",
            Scope::Local => "local",
        }
    }
}

/// What the settings files say about a plugin a launch loads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Enabled {
    /// The file whose `enabledPlugins` value decides, if one has a value.
    pub by: Option<Scope>,
    /// Whether the user's own file has true for it.
    pub by_user: bool,
}

/// A plugin a launch loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub name: String,
    pub source: Source,
    /// The folder it is read from: the `--plugin-dir` folder, the plugin's folder in a directory
    /// marketplace, or its install's copy.
    pub root: PathBuf,
    pub version: Option<String>,
    /// Its commands and skills, as the menu lists them.
    pub commands: Vec<Command>,
    pub agents: Vec<Agent>,
    /// The hook commands and the MCP servers it declares.
    pub hooks: usize,
    pub servers: usize,
    pub enabled: Enabled,
}

impl Plugin {
    pub fn key(&self) -> String {
        format!("{}@{}", self.name, self.source.suffix())
    }

    /// Whether print mode in an untrusted Workspace withholds its hooks and MCP servers
    /// (ADR 0052): only the Workspace's own project or local settings file enables the plugin. A
    /// `--plugin-dir` plugin comes from the command line, and a true in the user's file is the
    /// user's own, whatever a Workspace file says as well.
    pub fn withheld(&self) -> bool {
        self.source != Source::Inline
            && !self.enabled.by_user
            && matches!(self.enabled.by, Some(Scope::Project | Scope::Local))
    }
}

/// Each settings file's `enabledPlugins` entries, with the file's scope.
pub type EnabledPlugins = [(Scope, Vec<(String, bool)>)];

/// The `enabledPlugins` value that decides `key`, with the file it comes from: the local file's,
/// else the project file's, else the user file's.
pub fn deciding(values: &EnabledPlugins, key: &str) -> Option<(Scope, bool)> {
    deciding_with(values, key, true)
}

fn deciding_with(
    values: &EnabledPlugins,
    key: &str,
    allow_workspace_true: bool,
) -> Option<(Scope, bool)> {
    [Scope::Local, Scope::Project, Scope::User]
        .into_iter()
        .find_map(|scope| {
            let on = value(values, scope, key)?;
            (allow_workspace_true || scope == Scope::User || !on).then_some((scope, on))
        })
}

fn value(values: &EnabledPlugins, scope: Scope, key: &str) -> Option<bool> {
    let (_, entries) = values.iter().find(|(file, _)| *file == scope)?;
    let (_, value) = entries.iter().find(|(name, _)| name == key)?;
    Some(*value)
}

/// Whether a launch loads the plugin `key` from `source`, and what enables it: a `--plugin-dir`
/// plugin loads unless the deciding value is false. Skip a project or local true for an
/// inline plugin in an untrusted Workspace (ADR 0052). An installed plugin needs a true.
pub fn enabled(
    values: &EnabledPlugins,
    source: &Source,
    key: &str,
    trusted: bool,
) -> Option<Enabled> {
    let deciding = deciding_with(values, key, trusted || *source != Source::Inline);
    let loads = match source {
        Source::Inline => deciding.is_none_or(|(_, on)| on),
        Source::Market(_) => deciding.is_some_and(|(_, on)| on),
    };
    loads.then(|| Enabled {
        by: deciding.map(|(scope, _)| scope),
        by_user: value(values, Scope::User, key) == Some(true),
    })
}

/// Whether an `enabledPlugins` false hides the load failure of the `--plugin-dir` plugin `key`
/// (its folder's name, `@inline`), as the comparator decides it (evidence
/// 658ce079-33e2-4c9d-bda6-35eca8539af4, group q): the key is matched in any case, the nearest
/// file with a value decides, and for a folder inside the Workspace only a false of the user's
/// own or the local file counts, not one the project file shares (q01 to q13).
pub fn hides_failure(values: &EnabledPlugins, key: &str, inside_workspace: bool) -> bool {
    let key = key.to_lowercase();
    let deciding = [Scope::Local, Scope::Project, Scope::User]
        .into_iter()
        .find_map(|scope| {
            let (_, entries) = values.iter().find(|(file, _)| *file == scope)?;
            let (_, on) = entries
                .iter()
                .find(|(name, _)| name.to_lowercase() == key)?;
            Some((scope, *on))
        });
    matches!(deciding, Some((scope, false)) if !inside_workspace || scope != Scope::Project)
}

/// Check the manifest before registering any contribution (manifest-encoding, enc-10 to enc-12).
pub fn validate_manifest(manifest: &serde_json::Value) -> Result<(), String> {
    let Some(fields) = manifest.as_object() else {
        return Err(format!(
            "Invalid input: expected object, received {}",
            market::received(manifest)
        ));
    };
    for key in ["name", "version", "description"] {
        let Some(value) = fields.get(key) else {
            continue;
        };
        let Some(text) = value.as_str() else {
            return Err(format!(
                "{key}: Invalid input: expected string, received {}",
                market::received(value)
            ));
        };
        if key == "name" && !name::is_plugin_name(text) {
            let reason = if text.is_empty() {
                "Plugin must have a name"
            } else if text.contains(' ') {
                "Plugin name cannot contain spaces"
            } else {
                "Plugin name cannot contain control or bidirectional-formatting characters"
            };
            return Err(format!("name: {reason}"));
        }
    }
    Ok(())
}

/// What kind of failure a plugin_errors entry reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    /// The plugin's files do not read.
    Generic,
    /// The `--plugin-dir` folder is not there.
    PathNotFound,
}

impl FailureKind {
    pub fn name(self) -> &'static str {
        match self {
            FailureKind::Generic => "generic-error",
            FailureKind::PathNotFound => "path-not-found",
        }
    }
}

/// A plugin that did not load, as system/init's plugin_errors reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// `inline[{i}]` for the i-th `--plugin-dir` option, or the plugin's key.
    pub plugin: String,
    pub kind: FailureKind,
    pub message: String,
    pub path: PathBuf,
}

impl Failure {
    /// A `--plugin-dir` folder that is not there, at `path` (`shown` as text), reported as
    /// `plugin` (group q: q08, q10).
    pub fn missing(plugin: String, shown_path: &str, path: PathBuf) -> Failure {
        Failure {
            plugin,
            kind: FailureKind::PathNotFound,
            message: format!("Path not found: {}", shown(shown_path, SHOWN_PATH)),
            path,
        }
    }

    /// A manifest that is not valid JSON, in the folder `name`, with the parser's `detail`
    /// (json::parse's words), as the comparator shows it (evidence
    /// 2d8470be-a9e6-41ba-8299-52f8784963d2, batch A).
    pub fn corrupt_manifest(
        plugin: String,
        name: &str,
        manifest: &str,
        detail: &str,
        root: PathBuf,
    ) -> Failure {
        let text = format!(
            "Plugin {name} has a corrupt manifest file at {manifest}.\n\n\
             JSON parse error: JSON Parse error: {detail}"
        );
        Self::load(plugin, &text, root)
    }

    pub fn load(plugin: String, text: &str, root: PathBuf) -> Failure {
        Failure {
            plugin,
            kind: FailureKind::Generic,
            message: format!("Failed to load plugin: {}", shown(text, SHOWN)),
            path: root,
        }
    }
}

/// The longest text a failure's message shows, in UTF-16 units, before it is cut and ends with
/// '…'.
const SHOWN: usize = 500;

/// The longest path a missing folder's message shows (a static reading of the comparator's
/// message, which shows the path as it shows other names).
const SHOWN_PATH: usize = 300;

/// `text` as the comparator shows a plugin's failure, as measured (evidence
/// 2d8470be-a9e6-41ba-8299-52f8784963d2, batch A): a '?' and what follows it up to whitespace or
/// a quote are left out; an ANSI CSI sequence is left out; every control and format character,
/// U+2028 and U+2029 is a space; a backtick is a quote; a combining mark on punctuation is left
/// out (measured for U+0301 after a quote); runs of spaces are one; the ends are trimmed; and a
/// text over `limit` units is cut there and ends with '…'.
pub fn shown(text: &str, limit: usize) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '?' => {
                while chars
                    .next_if(|&c| !is_whitespace(c) && c != '"' && c != '\'')
                    .is_some()
                {}
            }
            '\u{1B}' if chars.peek() == Some(&'[') => skip_sequence(&mut chars),
            '`' => out.push('\''),
            c if is_control_or_format(c) => out.push(' '),
            c => out.push(c),
        }
    }
    let mut kept = String::with_capacity(out.len());
    for cluster in out.graphemes(true) {
        match cluster.chars().next() {
            Some(first) if first.is_ascii_punctuation() => kept.push(first),
            _ => kept.push_str(cluster),
        }
    }
    let mut collapsed = String::with_capacity(kept.len());
    for c in kept.trim_matches(' ').chars() {
        if !(c == ' ' && collapsed.ends_with(' ')) {
            collapsed.push(c);
        }
    }
    let mut units = 0;
    let mut cut = String::with_capacity(collapsed.len());
    for c in collapsed.chars() {
        units += c.len_utf16();
        if units > limit {
            cut.push('…');
            return cut;
        }
        cut.push(c);
    }
    cut
}

/// Passes the rest of an ANSI CSI sequence, from its `[`.
fn skip_sequence(chars: &mut Peekable<Chars>) {
    chars.next();
    while chars
        .next_if(|c| ('\u{20}'..='\u{3F}').contains(c))
        .is_some()
    {}
    chars.next_if(|c| ('\u{40}'..='\u{7E}').contains(c));
}

/// `text` as the comparator prints a plugin's name or version in a line of its own: without its
/// ANSI CSI sequences, and with a space for each other control or format character
/// (fixtures/extensions/plugin-uninstall-print.json, case `last/u-operand-text`;
/// plugin-prune-print.json, case `last/p-version-text`).
pub fn printable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\u{1B}' if chars.peek() == Some(&'[') => skip_sequence(&mut chars),
            c if is_control_or_format(c) => out.push(' '),
            c => out.push(c),
        }
    }
    out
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

    /// The name and the folder of every plugin: where its workflows are looked up, each time a
    /// name is, as the custom ones are (F12 R66).
    pub fn roots(&self) -> Vec<(String, PathBuf)> {
        (self.plugins.iter())
            .map(|plugin| (plugin.name.clone(), plugin.root.clone()))
            .collect()
    }
}

/// The folder names, under the profile's `plugins/cache`, of an install of the plugin `name` from
/// the marketplace `market` at `version`: `[market, name, version]`, each one plain folder name
/// (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B). In the two names every character but
/// an ASCII letter, digit, '-' and '_' is '-'; in the version '.' is kept too, and a version of
/// dots only is '-'. A character beyond U+FFFF is two '-', one for each UTF-16 unit (evidence
/// 658ce079-33e2-4c9d-bda6-35eca8539af4, c55). A plugin without a version is at `unknown`.
pub fn cache_folder(market: &str, name: &str, version: Option<&str>) -> [String; 3] {
    let plain = |text: &str, keep: &[char]| -> String {
        text.chars()
            .map(|c| match c.is_ascii_alphanumeric() || keep.contains(&c) {
                true => c.to_string(),
                false => "-".repeat(c.len_utf16()),
            })
            .collect()
    };
    let version = match version {
        None => "unknown".to_owned(),
        Some(version) => match plain(version, &['-', '_', '.']) {
            dots if dots.chars().all(|c| c == '.') => "-".to_owned(),
            version => version,
        },
    };
    [
        plain(market, &['-', '_']),
        plain(name, &['-', '_']),
        version,
    ]
}

/// A plugin's command `name` (subfolders joined with ':'), named and described as the menu lists
/// it: `{plugin}:{name}`, `({plugin}) {description}`. The prompt of a workflow's command asks for
/// the workflow by that name too.
pub fn command(plugin: &str, mut command: Command) -> Command {
    let name = format!("{plugin}:{}", command.name);
    let workflow = (command.file.as_mut()).and_then(|file| file.workflow.as_mut());
    if let Some(workflow) = workflow {
        Arc::make_mut(workflow).name.clone_from(&name);
    }
    Command {
        name,
        description: format!("({plugin}) {}", command.description),
        origin: Origin::Plugin,
        ..command
    }
}

/// A plugin's agent, named `{plugin}:{name}`.
pub fn agent(plugin: &str, agent: Agent) -> Agent {
    Agent {
        name: format!("{plugin}:{}", agent.name),
        ..agent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "c10-plugin@c10-market";

    fn values(
        user: Option<bool>,
        project: Option<bool>,
        local: Option<bool>,
    ) -> Vec<(Scope, Vec<(String, bool)>)> {
        [
            (Scope::User, user),
            (Scope::Project, project),
            (Scope::Local, local),
        ]
        .into_iter()
        .map(|(scope, value)| {
            let entries = value.map(|on| (KEY.to_owned(), on)).into_iter().collect();
            (scope, entries)
        })
        .collect()
    }

    #[test]
    fn the_nearest_file_with_a_value_decides() {
        assert_eq!(
            deciding(&values(Some(true), None, None), KEY),
            Some((Scope::User, true))
        );
        assert_eq!(
            deciding(&values(Some(true), Some(false), None), KEY),
            Some((Scope::Project, false))
        );
        assert_eq!(
            deciding(&values(None, Some(true), None), KEY),
            Some((Scope::Project, true))
        );
        assert_eq!(
            deciding(&values(Some(false), Some(false), Some(true)), KEY),
            Some((Scope::Local, true))
        );
        assert_eq!(deciding(&values(None, None, None), KEY), None);
        assert_eq!(
            deciding(&values(Some(true), None, None), "other@inline"),
            None
        );
    }

    #[test]
    fn an_installed_plugin_needs_a_true_and_an_inline_one_defaults_to_on() {
        let market = Source::Market("c10-market".into());
        assert_eq!(enabled(&values(None, None, None), &market, KEY, true), None);
        assert_eq!(
            enabled(&values(Some(true), Some(false), None), &market, KEY, true),
            None
        );
        assert_eq!(
            enabled(&values(Some(true), Some(true), None), &market, KEY, true),
            Some(Enabled {
                by: Some(Scope::Project),
                by_user: true
            })
        );
        assert_eq!(
            enabled(&values(None, None, None), &Source::Inline, KEY, true),
            Some(Enabled::default())
        );
        assert_eq!(
            enabled(&values(None, None, Some(false)), &Source::Inline, KEY, true),
            None
        );
    }

    #[test]
    fn inline_plugin_precedence_depends_on_workspace_trust() {
        let off = Some(false);
        let on = Some(true);
        // Only these trusted rows differ from round 2's "any false" rule:
        // (off, on, None), (off, None, on), (off, on, on), and (any user, off, on).
        for (user, project, local, trusted, untrusted) in [
            (None, None, None, true, true),
            (None, None, off, false, false),
            (None, None, on, true, true),
            (None, off, None, false, false),
            (None, off, off, false, false),
            (None, off, on, true, false),
            (None, on, None, true, true),
            (None, on, off, false, false),
            (None, on, on, true, true),
            (off, None, None, false, false),
            (off, None, off, false, false),
            (off, None, on, true, false),
            (off, off, None, false, false),
            (off, off, off, false, false),
            (off, off, on, true, false),
            (off, on, None, true, false),
            (off, on, off, false, false),
            (off, on, on, true, false),
            (on, None, None, true, true),
            (on, None, off, false, false),
            (on, None, on, true, true),
            (on, off, None, false, false),
            (on, off, off, false, false),
            (on, off, on, true, false),
            (on, on, None, true, true),
            (on, on, off, false, false),
            (on, on, on, true, true),
        ] {
            let settings = values(user, project, local);
            for (trusted, loaded) in [(true, trusted), (false, untrusted)] {
                assert_eq!(
                    enabled(&settings, &Source::Inline, KEY, trusted).is_some(),
                    loaded,
                    "{settings:?} trusted={trusted}"
                );
            }
        }
    }

    /// ADR 0052: withheld only when no true in the user's file enables the plugin.
    #[test]
    fn only_a_workspace_file_alone_withholds_a_marketplace_plugin() {
        let withheld = |source: Source, user, project, local| {
            let enabled = enabled(&values(user, project, local), &source, KEY, false)?;
            let plugin = Plugin {
                name: "c10-plugin".into(),
                source,
                root: PathBuf::new(),
                version: None,
                commands: Vec::new(),
                agents: Vec::new(),
                hooks: 1,
                servers: 0,
                enabled,
            };
            Some(plugin.withheld())
        };
        let market = || Source::Market("c10-market".into());
        assert_eq!(withheld(market(), None, Some(true), None), Some(true));
        assert_eq!(withheld(market(), None, None, Some(true)), Some(true));
        assert_eq!(
            withheld(market(), Some(false), Some(true), None),
            Some(true)
        );
        assert_eq!(
            withheld(market(), Some(true), Some(true), None),
            Some(false)
        );
        assert_eq!(
            withheld(market(), Some(true), None, Some(true)),
            Some(false)
        );
        assert_eq!(withheld(market(), Some(true), None, None), Some(false));
        assert_eq!(
            withheld(Source::Inline, None, Some(true), None),
            Some(false)
        );
    }

    #[test]
    fn keys_name_the_source() {
        let plugin = |source| Plugin {
            name: "p".into(),
            source,
            root: PathBuf::new(),
            version: None,
            commands: Vec::new(),
            agents: Vec::new(),
            hooks: 0,
            servers: 0,
            enabled: Enabled::default(),
        };
        assert_eq!(plugin(Source::Market("m".into())).key(), "p@m");
        assert_eq!(plugin(Source::Inline).key(), "p@inline");
    }

    /// Batch A of evidence 2d8470be-a9e6-41ba-8299-52f8784963d2: the engine's words as the
    /// comparator's plugin_errors show them.
    #[test]
    fn a_failure_shows_its_text_as_the_comparator_does() {
        let message = |folder: &str, detail: &str| {
            let failure = Failure::corrupt_manifest(
                "inline[0]".into(),
                folder,
                &format!("D:\\w\\{folder}\\.ryuzi-plugin\\plugin.json"),
                detail,
                PathBuf::new(),
            );
            failure.message
        };
        let at = |folder: &str, detail: &str| {
            format!(
                "Failed to load plugin: Plugin {folder} has a corrupt manifest file at \
                 D:\\w\\{folder}\\.ryuzi-plugin\\plugin.json. JSON parse error: JSON Parse error: \
                 {detail}"
            )
        };
        let cases = [
            ("Expected '}'", "Expected '}'"),
            ("Unrecognized token '`'", "Unrecognized token '''"),
            ("Unrecognized token '?'", "Unrecognized token ''"),
            ("Unrecognized token '\u{1B}'", "Unrecognized token ' '"),
            ("Unrecognized token '\u{C}'", "Unrecognized token ' '"),
            ("Unrecognized token '\u{FEFF}'", "Unrecognized token ' '"),
            ("Unrecognized token '\u{200B}'", "Unrecognized token ' '"),
            ("Unrecognized token '\u{2028}'", "Unrecognized token ' '"),
            ("Unrecognized token '\u{A0}'", "Unrecognized token '\u{A0}'"),
            ("Unrecognized token '\u{E9}'", "Unrecognized token '\u{E9}'"),
            ("Unrecognized token '\u{301}'", "Unrecognized token ''"),
            (
                "\"\\u\u{1B}[0m\" is not a valid unicode escape",
                "\"\\u\" is not a valid unicode escape",
            ),
            ("Invalid escape character  ", "Invalid escape character"),
            ("Invalid escape character ", "Invalid escape character"),
        ];
        for (detail, shown) in cases {
            assert_eq!(
                message("c10-plugin", detail),
                at("c10-plugin", shown),
                "{detail:?}"
            );
        }
        assert_eq!(
            message("c10  plugin", "Expected '}'"),
            at("c10 plugin", "Expected '}'")
        );
    }

    #[test]
    fn a_long_failure_is_cut_at_500_units() {
        let folder = format!("c10-plugin-{}", "x".repeat(90));
        let identifier = "a".repeat(200);
        let detail = format!("Unexpected identifier \"{identifier}...\"");
        let failure = Failure::corrupt_manifest(
            "inline[0]".into(),
            &folder,
            &format!(
                "D:\\{}\\{folder}\\.ryuzi-plugin\\plugin.json",
                "w".repeat(40)
            ),
            &detail,
            PathBuf::new(),
        );
        let shown = failure
            .message
            .strip_prefix("Failed to load plugin: ")
            .unwrap();
        assert_eq!(shown.encode_utf16().count(), 501);
        assert!(shown.ends_with("aaaa…"), "{shown}");
    }

    /// Group q of evidence 658ce079-33e2-4c9d-bda6-35eca8539af4.
    #[test]
    fn a_false_of_the_user_or_local_file_hides_a_failure_inside_the_workspace() {
        let key = "c10-plugin@inline";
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
        let cases = [
            (values(Some(false), None, None), true, true),
            (values(None, Some(false), None), true, false),
            (values(None, None, Some(false)), true, true),
            (values(None, Some(false), None), false, true),
            (values(Some(false), None, None), false, true),
            (values(Some(false), Some(true), None), true, false),
            (values(Some(true), None, Some(false)), true, true),
            (values(None, None, None), true, false),
            (values(None, None, None), false, false),
        ];
        for (values, inside, hidden) in cases {
            assert_eq!(
                hides_failure(&values, key, inside),
                hidden,
                "{values:?} {inside}"
            );
        }
        let folded = vec![(Scope::User, vec![("C10-Plugin@Inline".to_owned(), false)])];
        assert!(hides_failure(&folded, key, true));
    }

    #[test]
    fn a_missing_folder_is_path_not_found() {
        let failure = Failure::missing("inline[0]".into(), r"D:\w\a  b", r"D:\w\a  b".into());
        assert_eq!(failure.kind.name(), "path-not-found");
        assert_eq!(failure.message, r"Path not found: D:\w\a b");
        assert_eq!(failure.path, PathBuf::from(r"D:\w\a  b"));
        let long = format!(r"D:\{}", "x".repeat(400));
        let message = Failure::missing("inline[0]".into(), &long, long.clone().into()).message;
        let shown = message.strip_prefix("Path not found: ").unwrap();
        assert_eq!(shown.encode_utf16().count(), 301);
    }

    #[test]
    fn an_install_folder_is_three_plain_names() {
        let folder = |market, name, version| -> PathBuf {
            cache_folder(market, name, version).iter().collect()
        };
        let path = |parts: [&str; 3]| parts.iter().collect::<PathBuf>();
        let cases = [
            (
                "c10-market",
                "c10-plugin",
                Some("1.0\u{1F600}"),
                ["c10-market", "c10-plugin", "1.0--"],
            ),
            ("m\u{E9}", "p\u{1F600}", Some("\u{E9}"), ["m-", "p--", "-"]),
            (
                "c10-market",
                "c10-plugin",
                Some("1.0.0+build"),
                ["c10-market", "c10-plugin", "1.0.0-build"],
            ),
            (
                "c10-market",
                "c10-plugin",
                Some("..\\..\\..\\escaped"),
                ["c10-market", "c10-plugin", "..-..-..-escaped"],
            ),
            (
                "c10-market",
                "c10-plugin",
                Some(".."),
                ["c10-market", "c10-plugin", "-"],
            ),
            (
                "c10-market",
                "c10-plugin",
                Some("../../x/y"),
                ["c10-market", "c10-plugin", "..-..-x-y"],
            ),
            (
                "my.market",
                "c10.plugin",
                Some("0.0.1"),
                ["my-market", "c10-plugin", "0.0.1"],
            ),
            (
                "c10-market",
                "c10-plugin",
                None,
                ["c10-market", "c10-plugin", "unknown"],
            ),
            ("..", "..", Some("."), ["--", "--", "-"]),
            ("c:", "a/b", Some("C:\\x"), ["c-", "a-b", "C--x"]),
        ];
        for (market, name, version, expected) in cases {
            let found = folder(market, name, version);
            assert_eq!(found, path(expected), "{market} {name} {version:?}");
            assert!(
                found
                    .components()
                    .all(|part| matches!(part, std::path::Component::Normal(_))),
                "{found:?}"
            );
        }
    }
}
