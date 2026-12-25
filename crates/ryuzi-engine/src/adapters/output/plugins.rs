//! Plugins on disk (ADR 0046): reading a plugin folder's manifest, commands, skills, agents, hook
//! handlers and MCP servers without running any of them; the profile's `plugins/` folder, which
//! holds the marketplaces the user added (`known_marketplaces.json`) and the installed plugins
//! (`installed_plugins.json` and copies in `cache/`); and adding a directory marketplace and
//! installing from it, as the comparator's CLI forms do
//! (fixtures/extensions/plugin-dir-print.json, enabled-plugins-and-disable-all-hooks-print.json,
//! plugin-marketplace-install-remove-120x40.json; evidence 2d8470be-a9e6-41ba-8299-52f8784963d2
//! and 658ce079-33e2-4c9d-bda6-35eca8539af4). Nothing is fetched: a directory marketplace is read
//! where it lies. The plugin files are read as the comparator's runtime reads JSON
//! (`plugin::json`).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR_STR};

use serde_json::{json, Map, Value};

use super::settings::{self, Unloadable};
use super::{agents, commands, digest, instructions, process, profile};
use crate::domain::agent;
use crate::domain::command::{Command, Origin};
use crate::domain::plugin::market::{self, EntrySource};
use crate::domain::plugin::market_source::{self, Form, LinkRefusal};
use crate::domain::plugin::name::{self, Operand, Unbacked};
use crate::domain::plugin::{self, json as engine, Failure, Inventory, Plugin, Scope, Source};

/// The manifest folder of a plugin or a marketplace (ADR 0046).
pub const MANIFEST_FOLDER: &str = ".ryuzi-plugin";

/// Prefer Ryuzi's file even if it cannot be read. Keep its path in missing-file notices.
fn manifest_path(root: &Path, file: &str) -> PathBuf {
    let primary = root.join(MANIFEST_FOLDER).join(file);
    if matches!(primary.try_exists(), Ok(false)) {
        let fallback = root.join(".claude-plugin").join(file);
        if !matches!(fallback.try_exists(), Ok(false)) {
            return fallback;
        }
    }
    primary
}

pub(super) fn environment<'a>(root: &'a str, data: &'a str) -> [(&'static str, &'a str); 4] {
    [
        ("RYUZI_PLUGIN_ROOT", root),
        ("RYUZI_PLUGIN_DATA", data),
        ("CLAUDE_PLUGIN_ROOT", root),
        ("CLAUDE_PLUGIN_DATA", data),
    ]
}

/// The plugins a launch in `workspace` loads: those of the `--plugin-dir` options `dirs`, unless
/// an `enabledPlugins` value turns one off, then the installed ones an `enabledPlugins` value
/// turns on, each read from its marketplace's folder, else from its install's copy. A
/// `--plugin-dir` folder that fails to load is reported unless an `enabledPlugins` false hides it
/// (`plugin::hides_failure`). Nothing is written: the comparator makes a plugin's
/// `data/{name}-{market}` folder only when one of its hooks runs (evidence
/// 8460b317-c0a0-413d-bac5-98d350b3115f).
pub fn load(workspace: &Path, dirs: &[String], trusted: bool) -> Inventory {
    let data_dir = profile::data_dir();
    load_with(workspace, data_dir.as_deref(), dirs, true, trusted)
}

/// The inventory counts handlers. Read their display fields only for loaded plugins.
pub fn hooks(loaded: &Inventory) -> Vec<settings::hooks::Hook> {
    let mut records = Vec::new();
    for (plugin, file) in hook_files(loaded) {
        let source = settings::hooks::Source::Plugin(plugin.name.clone());
        settings::hooks::collect(&file, source, &mut records);
    }
    records
}

/// Hook declarations for display, counting or execution. The caller applies ADR 0052 before running any.
pub(super) fn hook_files(loaded: &Inventory) -> impl Iterator<Item = (&Plugin, Value)> {
    loaded.plugins.iter().filter_map(|plugin| {
        if plugin.hooks == 0 {
            return None;
        }
        let file = read_json(&plugin.root.join("hooks/hooks.json"))?;
        Some((plugin, file))
    })
}

/// Reloads the prompt contributions with the same plugin resolution as launch.
pub fn prompt_commands(workspace: &Path, data_dir: Option<&Path>, dirs: &[String]) -> Vec<Command> {
    load_with(workspace, data_dir, dirs, false, true).commands()
}

fn load_with(
    workspace: &Path,
    data_dir: Option<&Path>,
    dirs: &[String],
    read_extensions: bool,
    trusted: bool,
) -> Inventory {
    let enabled = settings::enabled_plugins(workspace, data_dir);
    let mut inventory = Inventory::default();
    let mut seen = HashSet::new();
    for (index, dir) in dirs.iter().enumerate() {
        let root = instructions::normalize(&workspace.join(dir));
        if !seen.insert(root.clone()) {
            continue;
        }
        match read(
            &root,
            Source::Inline,
            format!("inline[{index}]"),
            read_extensions,
        ) {
            Ok(mut plugin) => {
                let key = plugin.key();
                if let Some(on) = plugin::enabled(&enabled, &plugin.source, &key, trusted) {
                    plugin.enabled = on;
                    inventory.plugins.push(plugin);
                }
            }
            Err(failure) => {
                let key = format!("{}@inline", folder_key(&root));
                if !plugin::hides_failure(&enabled, &key, within(&root, workspace)) {
                    inventory.failures.push(failure);
                }
            }
        }
    }
    let folder = data_dir.map(plugins_dir);
    let read_file = |name: &str| read_object(&folder.as_ref()?.join(name));
    let installed = read_file("installed_plugins.json")
        .and_then(|installed| installed.get("plugins")?.as_object().cloned())
        .unwrap_or_default();
    let known = read_file("known_marketplaces.json").unwrap_or_default();
    let mut markets: HashMap<&str, Option<Market>> = HashMap::new();
    for (key, records) in &installed {
        let Some((name, market)) = key.rsplit_once('@') else {
            continue;
        };
        let source = Source::Market(market.to_owned());
        let Some(on) = plugin::enabled(&enabled, &source, key, trusted) else {
            continue;
        };
        let found = markets
            .entry(market)
            .or_insert_with(|| Market::known(&known, market));
        let root = found.as_ref().and_then(|market| market.plugin_root(name));
        let Some(root) = root.or_else(|| install_path(records)) else {
            continue;
        };
        match read(&root, source, key.clone(), read_extensions) {
            Ok(mut plugin) => {
                plugin.enabled = on;
                inventory.plugins.push(plugin);
            }
            Err(failure) => inventory.failures.push(failure),
        }
    }
    inventory
}

/// The name a `--plugin-dir` folder's key has before `@inline`: the folder's name, without a
/// `.zip` extension.
fn folder_key(root: &Path) -> String {
    let folder = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match folder.strip_suffix(".zip") {
        Some(stem) => stem.to_owned(),
        None => folder,
    }
}

/// Whether `path` is `workspace` or below it, in any case.
fn within(path: &Path, workspace: &Path) -> bool {
    let folded = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    folded(path).starts_with(folded(workspace))
}

/// The plugin in `root` from `source`, or why it failed to load, reported as `id`.
fn read(root: &Path, source: Source, id: String, read_extensions: bool) -> Result<Plugin, Failure> {
    if !root.is_dir() {
        let shown = root.display().to_string();
        return Err(Failure::missing(id, &shown, root.into()));
    }
    let folder = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let manifest_file = manifest_path(root, "plugin.json");
    let invalid = |detail: String| {
        let text = format!(
            "Plugin {folder} has an invalid manifest file at {}. {detail}",
            manifest_file.display()
        );
        Failure::load(id.clone(), &text, root.into())
    };
    let manifest = match fs::read(&manifest_file) {
        Ok(bytes) => match engine::parse(&decoded(&bytes)) {
            Ok(manifest) => {
                plugin::validate_manifest(&manifest)
                    .map_err(|issue| invalid(format!("Validation errors: {issue}")))?;
                manifest
            }
            Err(detail) => {
                let shown = manifest_file.display().to_string();
                let failure = Failure::corrupt_manifest(id, &folder, &shown, &detail, root.into());
                return Err(failure);
            }
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Value::Null,
        Err(error) => return Err(invalid(error.to_string())),
    };
    let text = |key: &str| Some(manifest.get(key)?.as_str()?.to_owned());
    let name = text("name").unwrap_or(folder);
    let mut commands: Vec<_> = commands::read_folder(&root.join("commands"), Origin::Plugin)
        .into_iter()
        .map(|command| plugin::command(&name, command))
        .collect();
    commands.extend(
        commands::read_skills(&root.join("skills"), Origin::Plugin)
            .into_iter()
            .map(|mut skill| {
                skill.aliases.push(skill.name.clone());
                plugin::command(&name, skill)
            }),
    );
    let (agents, hooks, servers) = if read_extensions {
        (
            agents::read_folder(&root.join("agents"), agent::Source::Plugin)
                .into_iter()
                .map(|agent| plugin::agent(&name, agent))
                .collect(),
            hook_handlers(&root.join("hooks").join("hooks.json")),
            servers(root).map_or(0, |entries| entries.len()),
        )
    } else {
        Default::default()
    };
    Ok(Plugin {
        version: text("version"),
        root: root.to_path_buf(),
        source,
        commands,
        agents,
        hooks,
        servers,
        enabled: Default::default(),
        name,
    })
}

/// A file's bytes as the comparator's runtime reads them: UTF-8, an invalid sequence as U+FFFD,
/// one leading byte order mark left out (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch A:
/// a34, a35, a62).
fn decoded(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_owned()
}

/// The hook handlers of a hooks file: every entry of each matcher's `hooks` list, for every
/// event.
fn hook_handlers(file: &Path) -> usize {
    let Some(hooks) = read_json(file) else {
        return 0;
    };
    let Some(events) = hooks.get("hooks").and_then(Value::as_object) else {
        return 0;
    };
    events
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(|matcher| matcher.get("hooks")?.as_array())
        .map(Vec::len)
        .sum()
}

/// The server file is optional. Keep file errors separate from individual launch failures.
fn servers(root: &Path) -> Result<Map<String, Value>, String> {
    let bytes = match fs::read(root.join(".mcp.json")) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(format!("Cannot read .mcp.json: {e}")),
    };
    let mut file =
        engine::parse(&decoded(&bytes)).map_err(|e| format!("Invalid JSON in .mcp.json: {e}"))?;
    match file.get_mut("mcpServers").map(Value::take) {
        Some(Value::Object(servers)) => Ok(servers),
        _ => Err("Expected .mcp.json to contain an mcpServers object".into()),
    }
}

/// Only a directory named on this command line supplies servers (ADR 0052).
pub fn mcp_servers<'a>(
    loaded: &'a Inventory,
    notices: &mut Vec<String>,
) -> Vec<(&'a Plugin, Map<String, Value>)> {
    let mut files = Vec::new();
    for plugin in &loaded.plugins {
        if plugin.source != Source::Inline || plugin.withheld() {
            continue;
        }
        match servers(&plugin.root) {
            Ok(entries) if !entries.is_empty() => files.push((plugin, entries)),
            Ok(_) => {}
            Err(error) => notices.push(format!("Plugin {:?}: {error}", plugin.name)),
        }
    }
    files
}

fn read_json(file: &Path) -> Option<Value> {
    engine::parse(&decoded(&fs::read(file).ok()?)).ok()
}

fn read_object(file: &Path) -> Option<Map<String, Value>> {
    match read_json(file)? {
        Value::Object(object) => Some(object),
        _ => None,
    }
}

/// The profile's `plugins` folder.
fn plugins_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("plugins")
}

/// The first install record's copy, from a plugin's records in `installed_plugins.json`, if it is
/// there.
fn install_path(records: &Value) -> Option<PathBuf> {
    let path = records.as_array()?.first()?.get("installPath")?.as_str()?;
    Some(PathBuf::from(path)).filter(|path| path.is_dir())
}

/// A directory marketplace the user added: its folder and its manifest.
pub struct Market {
    location: PathBuf,
    manifest: Value,
}

impl Market {
    /// The marketplace `name` of `known_marketplaces.json`'s entries `known`, if its manifest
    /// reads.
    pub fn known(known: &Map<String, Value>, name: &str) -> Option<Market> {
        let location = known.get(name)?.get("installLocation")?.as_str()?;
        let location = PathBuf::from(location);
        let manifest = read_json(&manifest_path(&location, "marketplace.json"))?;
        Some(Market { location, manifest })
    }

    /// Its entry for the plugin `name`, if it offers one.
    fn entry(&self, name: &str) -> Option<market::Entry> {
        market::entries(&self.manifest)
            .into_iter()
            .find(|entry| entry.name == name)
    }

    /// The folder of its plugin `name`, if its entry is a folder of the marketplace that is there.
    fn plugin_root(&self, name: &str) -> Option<PathBuf> {
        match self.entry(name)?.source {
            EntrySource::Path { parts, trailing } => {
                Some(self.folder(&parts, trailing)).filter(|root| root.is_dir())
            }
            _ => None,
        }
    }

    /// Its folder with the path `parts` (and a final separator when `trailing`), joined as text as
    /// the comparator joins it, so a part such as `a:b` stays a part (evidence
    /// 1f29efce-6959-4b90-8109-ce8517823f23: g01, g02, g19).
    fn folder(&self, parts: &[String], trailing: bool) -> PathBuf {
        let mut folder = self.location.as_os_str().to_owned();
        for part in parts {
            if !folder.to_string_lossy().ends_with(['/', '\\']) {
                folder.push(MAIN_SEPARATOR_STR);
            }
            folder.push(part);
        }
        if trailing {
            folder.push(MAIN_SEPARATOR_STR);
        }
        PathBuf::from(folder)
    }
}

/// Why a `plugin` form changed nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    /// `known_marketplaces.json` is not JSON: the parser's words.
    Marketplaces(String),
    /// `known_marketplaces.json` is JSON but not an object: the type it is.
    MarketplacesShape(&'static str),
    /// The folder has no marketplace manifest at this path.
    NoMarketplaceFile(PathBuf),
    /// The marketplace manifest at `file` is not JSON: the parser's words.
    MarketplaceJson { file: PathBuf, detail: String },
    /// The schema refuses the marketplace manifest at `file`, for these issues.
    MarketplaceSchema { file: PathBuf, issues: Vec<String> },
    /// The manifest names one of the comparator vendor's own marketplaces.
    Official(String),
    /// The marketplace's name cannot be part of a plugin id.
    NotAnId(String),
    /// The marketplace's name is a member every JavaScript object inherits.
    Inherited(String),
    /// The marketplace's name cannot be a folder of its own.
    NotAFolder(String),
    /// The plugin comes from a source no marketplace backs; for `@skills-dir`, the folder shown.
    Unbacked { kind: Unbacked, skills: String },
    /// The marketplace or the plugin is not known.
    NotFound { plugin: String, market: String },
    /// No marketplace the user added offers the plugin.
    NotFoundAnywhere(String),
    /// The marketplace's entry for the plugin is invalid: the schema's words.
    EntryInvalid(String),
    /// The entry's path leaves the marketplace's folder: the plugin's key.
    EntryOutside(String),
    /// The entry's source is a package or a repository, which Ryuzi does not fetch: the key.
    EntryElsewhere(String),
    /// The plugin's name cannot be part of a plugin id: the key.
    PluginNotAnId(String),
    /// The entry's folder is not there: its path.
    SourceMissing(PathBuf),
    /// The entry's path is a file, not a folder: its path.
    SourceNotFolder(PathBuf),
    /// At install, the scope's settings file at this path is not JSON.
    Settings(PathBuf),
    /// At add, the scope's settings file at this path is not JSON; `known_marketplaces.json` has
    /// the marketplace.
    AddSettings(PathBuf),
    /// The source `add` is given is no path, repository or web address.
    SourceFormat,
    /// The path `add` is given is not there.
    NoSuchPath(PathBuf),
    /// The path `add` is given is a file other than a marketplace's `.json`.
    NotAJsonFile(PathBuf),
    /// `--scope` names no scope.
    UnknownScope(String),
    /// An install link may not name the source.
    Link(LinkRefusal),
    /// The source an install link names is not added yet, and Ryuzi fetches none.
    Unfetched,
    /// A file could not be read or written: the system's words.
    Io(String),
}

/// The entries of `known_marketplaces.json` at `file`; none when there is no file. A file that is
/// not a JSON object is refused, and stays as it is.
pub fn known_marketplaces(file: &Path) -> Result<Map<String, Value>, Refusal> {
    match fs::read(file) {
        Ok(bytes) => match engine::parse(&decoded(&bytes)) {
            Ok(Value::Object(known)) => Ok(known),
            Ok(other) => Err(Refusal::MarketplacesShape(market::received(&other))),
            Err(detail) => Err(Refusal::Marketplaces(detail)),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Map::new()),
        Err(error) => Err(refusal(error)),
    }
}

fn refusal(error: io::Error) -> Refusal {
    Refusal::Io(error.to_string())
}

fn no_profile() -> Refusal {
    Refusal::Io("no profile folder".into())
}

/// What `plugin marketplace add` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Added {
    /// The marketplace `name` is added from `path` and declared in the settings of `scope`.
    /// `moved` is the folder a marketplace of this name was added from before (c54); `ignored`
    /// is that settings file when it does not load after the change, and why (c48).
    New {
        name: String,
        path: String,
        scope: Scope,
        moved: Option<String>,
        ignored: Option<(PathBuf, Unloadable)>,
    },
    /// The marketplace was already on disk and was declared again in the settings of `scope`.
    Again {
        name: String,
        scope: Scope,
        ignored: Option<(PathBuf, Unloadable)>,
    },
    /// The marketplace of this name is already added from the source an install link names;
    /// nothing changed.
    Linked(String),
}

/// Adds the directory marketplace at `source`, relative to `workspace`: it is recorded in
/// `known_marketplaces.json` and then declared in the settings of the scope `scope` names, and the
/// profile gains an empty `marketplaces` folder. Adding the same folder again leaves the
/// marketplace record alone but still orders the settings by schema (measured on 2026-12-14,
/// ticket 42). With `from_link`, as for an install link, the source must be one a link may name:
/// one already added changes nothing, and any other would have to be fetched.
/// A source that cannot be read, and then an unknown scope, refuse before anything is read or
/// written (fixtures/extensions/plugin-marketplace-add-options-print.json). An unreadable
/// `known_marketplaces.json` refuses before anything is written; a folder without a marketplace manifest, or one whose manifest the schema or the
/// name rules refuse, after the `marketplaces` folder is made (evidence
/// 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B: b08, b16, b17; evidence
/// 658ce079-33e2-4c9d-bda6-35eca8539af4, groups c and d).
pub fn add_marketplace(
    workspace: &Path,
    source: &str,
    scope: &str,
    from_link: bool,
) -> Result<Added, Refusal> {
    let source = source.trim();
    let location = instructions::normalize(&workspace.join(source));
    let link = match from_link {
        true => Some(market_source::link(source).map_err(Refusal::Link)?),
        false => {
            check_source(source, &location)?;
            None
        }
    };
    let scope = Scope::parse(scope).ok_or_else(|| Refusal::UnknownScope(scope.to_owned()))?;
    let folder = profile::data_dir()
        .as_deref()
        .map(plugins_dir)
        .ok_or_else(no_profile)?;
    if let Some(link) = link {
        if let Some(name) = added_from(&link)? {
            return Ok(Added::Linked(name));
        }
        // The comparator has made the folder by the time it fetches.
        fs::create_dir_all(folder.join("marketplaces")).map_err(refusal)?;
        return Err(Refusal::Unfetched);
    }
    let known_file = folder.join("known_marketplaces.json");
    let mut known = known_marketplaces(&known_file)?;
    fs::create_dir_all(folder.join("marketplaces")).map_err(refusal)?;
    let file = manifest_path(&location, "marketplace.json");
    let Ok(bytes) = fs::read(&file) else {
        return Err(Refusal::NoMarketplaceFile(file));
    };
    let manifest = match engine::parse(&decoded(&bytes)) {
        Ok(manifest) => manifest,
        Err(detail) => return Err(Refusal::MarketplaceJson { file, detail }),
    };
    let issues = market::issues(&manifest);
    let Some(name) = manifest.get("name").and_then(Value::as_str) else {
        return Err(Refusal::MarketplaceSchema { file, issues });
    };
    if !issues.is_empty() {
        return Err(Refusal::MarketplaceSchema { file, issues });
    }
    let name = name.to_owned();
    let added = known.contains_key(&name);
    if name::is_official(&name) {
        return Err(Refusal::Official(name));
    }
    if !added && !name::is_id_part(&name) {
        return Err(Refusal::NotAnId(name));
    }
    if !added && name::is_inherited(&name) {
        return Err(Refusal::Inherited(name));
    }
    if !name::is_plain_folder(&name) {
        return Err(Refusal::NotAFolder(name));
    }
    let path = location.display().to_string();
    let before = known
        .get(&name)
        .and_then(|entry| Some(entry.get("source")?.get("path")?.as_str()?.to_owned()));
    let again = before.as_deref() == Some(path.as_str());
    let declaring = settings::scope_file(scope, workspace).ok_or_else(no_profile)?;
    if !again {
        let entry = json!({
            "source": {"source": "directory", "path": path},
            "installLocation": path,
            "lastUpdated": process::iso_time(process::now_ms()),
        });
        known.insert(name.clone(), entry);
        write_json(&known_file, &known).map_err(refusal)?;
    }
    let unloadable = settings::add_marketplace(&declaring, &name, &path).map_err(|error| {
        match error.kind() {
            io::ErrorKind::InvalidData => Refusal::AddSettings(declaring.clone()),
            _ => refusal(error),
        }
    })?;
    let ignored = unloadable.map(|why| (declaring, why));
    if again {
        return Ok(Added::Again {
            name,
            scope,
            ignored,
        });
    }
    Ok(Added::New {
        name,
        path,
        scope,
        moved: before,
        ignored,
    })
}

/// Refuses a source `add` cannot read: one that is no path or address, and a path that is not
/// there or is a file other than a `.json` one.
fn check_source(source: &str, location: &Path) -> Result<(), Refusal> {
    match market_source::form(source) {
        Form::Other => Ok(()),
        Form::Neither => Err(Refusal::SourceFormat),
        Form::Path => match fs::metadata(location) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                Err(Refusal::NoSuchPath(location.into()))
            }
            Ok(found) if found.is_file() && location.extension() != Some("json".as_ref()) => {
                Err(Refusal::NotAJsonFile(location.into()))
            }
            // Any other failure shows when the manifest is read.
            _ => Ok(()),
        },
    }
}

/// The name of the added marketplace an install link's `source` would reuse, if one is added from
/// it. Nothing is written.
pub fn linked_marketplace(source: &str) -> Result<Option<String>, Refusal> {
    added_from(&market_source::link(source.trim()).map_err(Refusal::Link)?)
}

/// The name of the marketplace `known_marketplaces.json` records from the source `link`.
fn added_from(link: &Value) -> Result<Option<String>, Refusal> {
    let folder = profile::data_dir()
        .as_deref()
        .map(plugins_dir)
        .ok_or_else(no_profile)?;
    let known = known_marketplaces(&folder.join("known_marketplaces.json"))?;
    Ok(market_source::known_as(&known, link))
}

fn settings_refusal(error: io::Error, file: PathBuf) -> Refusal {
    match error.kind() {
        io::ErrorKind::InvalidData => Refusal::Settings(file),
        _ => refusal(error),
    }
}

/// What `plugin install` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    /// The plugin `key` is installed. `ignored` is the scope's settings file when it does not load
    /// after the change, and why: it does not enable the plugin.
    New {
        key: String,
        ignored: Option<(PathBuf, Unloadable)>,
    },
    /// The plugin `key` was already installed at the scope; nothing changed. `root` is the folder
    /// it loads from; `recorded` the version its install recorded, and `available` the version
    /// it has now, if it has one (evidence 23f61f70-2f68-4074-b55f-cbc682e4957f: f02, e38;
    /// 1f29efce-6959-4b90-8109-ce8517823f23: g12, g13, g14).
    Again {
        key: String,
        root: PathBuf,
        recorded: Option<String>,
        available: Option<String>,
    },
}

/// Installs the plugin `operand` names (`{plugin}@{market}`, or `{plugin}` from the first
/// marketplace the user added that offers it) at `scope` in `workspace`: a copy goes to
/// `cache/{market}/{plugin}/{version}` (`plugin::cache_folder`), `installed_plugins.json` records
/// it, and the scope's settings file enables it. Every refusal comes before anything is written.
/// A nonempty manifest version wins over the marketplace entry's version, even when it is
/// only whitespace (measured on 2026-12-14, ticket 42).
/// An `installed_plugins.json` that is not a JSON object whose `plugins` is an object is kept as
/// `installed_plugins.unreadable.{date}.{digest}.kept` and replaced by one with only this install
/// (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B; 658ce079-33e2-4c9d-bda6-35eca8539af4,
/// groups c and d).
pub fn install(workspace: &Path, operand: &str, scope: Scope) -> Result<Installed, Refusal> {
    let folder = profile::data_dir()
        .as_deref()
        .map(plugins_dir)
        .ok_or_else(no_profile)?;
    let (name, market) = match name::operand(operand) {
        Operand::Unbacked(kind) => {
            let skills = skills_folder().unwrap_or_default();
            return Err(Refusal::Unbacked { kind, skills });
        }
        Operand::Plugin { name, market } => (name, market),
    };
    let known = known_marketplaces(&folder.join("known_marketplaces.json"))?;
    let found = match &market {
        Some(market) => Market::known(&known, market)
            .and_then(|found| Some((market.clone(), found.entry(&name)?, found))),
        None => known.keys().find_map(|market| {
            let found = Market::known(&known, market)?;
            Some((market.clone(), found.entry(&name)?, found))
        }),
    };
    let not_found = || match &market {
        Some(market) => Refusal::NotFound {
            plugin: name.clone(),
            market: market.clone(),
        },
        None => Refusal::NotFoundAnywhere(name.clone()),
    };
    let (market, entry, found) = found.ok_or_else(not_found)?;
    let key = format!("{name}@{market}");
    let root = match entry.source {
        EntrySource::Path { parts, trailing } => found.folder(&parts, trailing),
        EntrySource::Invalid(words) => return Err(Refusal::EntryInvalid(words)),
        EntrySource::Outside => return Err(Refusal::EntryOutside(key)),
        EntrySource::Elsewhere => return Err(Refusal::EntryElsewhere(key)),
    };
    if !name::is_id_part(&name) {
        return Err(Refusal::PluginNotAnId(key));
    }
    let installed_file = folder.join("installed_plugins.json");
    let InstalledFile {
        object: mut installed,
        unreadable,
    } = installed_plugins(&installed_file)?;
    let project = workspace.display().to_string();
    let same = |record: &Value| {
        record.get("scope").and_then(Value::as_str) == Some(scope.name())
            && (scope == Scope::User
                || record.get("projectPath").and_then(Value::as_str) == Some(project.as_str()))
    };
    // The plugin's version: its manifest's, unless that is empty, else its entry's (evidence
    // 1f29efce-6959-4b90-8109-ce8517823f23: g10, g11).
    let version = read_json(&manifest_path(&root, "plugin.json"))
        .and_then(|manifest| Some(manifest.get("version")?.as_str()?.to_owned()))
        .filter(|version| !version.is_empty())
        .or(entry.version);
    let record = installed
        .get("plugins")
        .and_then(|plugins| plugins.get(&key))
        .and_then(Value::as_array)
        .and_then(|records| records.iter().find(|record| same(record)));
    if let Some(record) = record {
        let recorded = record.get("version").and_then(Value::as_str);
        return Ok(Installed::Again {
            key,
            root,
            recorded: recorded.map(str::to_owned),
            available: version,
        });
    }
    let settings_file = settings::scope_file(scope, workspace).ok_or_else(no_profile)?;
    settings::changeable(&settings_file)
        .map_err(|error| settings_refusal(error, settings_file.clone()))?;
    // The comparator's copy says why it cannot read the entry's folder (evidence
    // 23f61f70-2f68-4074-b55f-cbc682e4957f: e32, f08).
    match fs::metadata(&root) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(Refusal::SourceNotFolder(root)),
        Err(_) => return Err(Refusal::SourceMissing(root)),
    }
    let cache_root = folder.join("cache");
    let cache = plugin::cache_folder(&market, &name, version.as_deref())
        .iter()
        .fold(cache_root.clone(), |path, part| path.join(part));
    if !inside(&cache, &cache_root) {
        return Err(Refusal::Io(format!(
            "{} is outside {}",
            cache.display(),
            cache_root.display()
        )));
    }
    replace_tree(&root, &cache).map_err(refusal)?;
    let now = process::iso_time(process::now_ms());
    if let Some(bytes) = unreadable {
        let date = now.get(..10).unwrap_or(&now);
        let digest = digest::sha256_hex(&bytes);
        let kept = format!("installed_plugins.unreadable.{date}.{}.kept", &digest[..12]);
        fs::write(folder.join(kept), bytes).map_err(refusal)?;
    }
    let mut record = json!({
        "scope": scope.name(),
        "installPath": cache.display().to_string(),
        "version": version.as_deref().unwrap_or("unknown"),
        "installedAt": now,
        "lastUpdated": now,
    });
    if scope != Scope::User {
        record["projectPath"] = Value::from(project.as_str());
    }
    installed.insert("version".into(), Value::from(2));
    let plugins = installed
        .entry("plugins")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(plugins) = plugins.as_object_mut() {
        let records = plugins
            .entry(key.clone())
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Some(records) = records.as_array_mut() {
            records.retain(|known| !same(known));
            records.push(record);
        }
    }
    write_json(&installed_file, &installed).map_err(refusal)?;
    let unloadable = settings::enable_plugin(&settings_file, &key)
        .map_err(|error| settings_refusal(error, settings_file.clone()))?;
    Ok(Installed::New {
        key,
        ignored: unloadable.map(|why| (settings_file, why)),
    })
}

/// The profile's skills folder, with the home folder as `~`, as an `@skills-dir` refusal shows it
/// (c06: `~\profile\skills/`).
fn skills_folder() -> Option<String> {
    let skills = profile::data_dir()?.join("skills");
    let shown = match profile::home_dir() {
        Some(home) => match skills.strip_prefix(&home) {
            Ok(rest) => Path::new("~").join(rest),
            Err(_) => skills,
        },
        None => skills,
    };
    Some(format!("{}/", shown.display()))
}

/// `installed_plugins.json` as an install finds it.
pub struct InstalledFile {
    /// Its object; empty when there is no file or it is not one.
    pub object: Map<String, Value>,
    /// Its bytes when they are not a JSON object whose `plugins` is an object, to be kept.
    pub unreadable: Option<Vec<u8>>,
}

pub fn installed_plugins(file: &Path) -> Result<InstalledFile, Refusal> {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(InstalledFile {
                object: Map::new(),
                unreadable: None,
            })
        }
        Err(error) => return Err(refusal(error)),
    };
    Ok(match engine::parse(&decoded(&bytes)) {
        Ok(Value::Object(object)) if object.get("plugins").is_none_or(Value::is_object) => {
            InstalledFile {
                object,
                unreadable: None,
            }
        }
        _ => InstalledFile {
            object: Map::new(),
            unreadable: Some(bytes),
        },
    })
}

/// Writes `object` to `file` with two-space indents, without a final line feed.
fn write_json(file: &Path, object: &Map<String, Value>) -> io::Result<()> {
    fs::write(file, serde_json::to_string_pretty(object)?)
}

/// Whether `path` is below `root`, by plain folder names only.
fn inside(path: &Path, root: &Path) -> bool {
    path.strip_prefix(root).is_ok_and(|rest| {
        rest.components().next().is_some()
            && rest
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
    })
}

/// Makes `to` a copy of the folder `from`: the copy is made beside it first, and only a complete
/// one takes the place of what was there, stale files and all.
fn replace_tree(from: &Path, to: &Path) -> io::Result<()> {
    let (Some(parent), Some(name)) = (to.parent(), to.file_name()) else {
        return Err(io::Error::other("no folder to install into"));
    };
    fs::create_dir_all(parent)?;
    let mut staging = name.to_os_string();
    staging.push(format!(".{}.partial", std::process::id()));
    let staging = parent.join(staging);
    let _ = fs::remove_dir_all(&staging);
    if let Err(error) = copy_tree(from, &staging, &mut Vec::new()) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    match fs::symlink_metadata(to) {
        Ok(found) if found.is_dir() => fs::remove_dir_all(to)?,
        Ok(_) => fs::remove_file(to)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    fs::rename(&staging, to)
}

/// Copies the folder `from` and everything in it to `to`, following links. `copying` holds the
/// folders being copied, as their real paths: a link to one of them, which would copy without
/// end, ends the install.
fn copy_tree(from: &Path, to: &Path, copying: &mut Vec<PathBuf>) -> io::Result<()> {
    let real = fs::canonicalize(from)?;
    if copying.contains(&real) {
        return Err(io::Error::other(format!(
            "{} links to a folder it is in",
            from.display()
        )));
    }
    copying.push(real);
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let target = to.join(entry.file_name());
        if fs::metadata(&source)?.is_dir() {
            copy_tree(&source, &target, copying)?;
        } else {
            fs::copy(&source, &target)?;
        }
    }
    copying.pop();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loaded_plugins_contribute_hooks() {
        let scratch = profile::tests::Scratch::new("hook-plugins");
        for name in ["active", "disabled"] {
            let folder = scratch.0.join(name).join("hooks");
            fs::create_dir_all(&folder).unwrap();
            fs::write(
                folder.join("hooks.json"),
                r#"{"hooks":{"Stop":[{"hooks":[{},{"type":"command","command":"finish"}]}]}}"#,
            )
            .unwrap();
        }
        fs::create_dir(scratch.0.join(".ryuzi")).unwrap();
        fs::write(
            scratch.0.join(settings::PROJECT_FILE),
            r#"{"enabledPlugins":{"disabled@inline":false}}"#,
        )
        .unwrap();
        let loaded = load_with(
            &scratch.0,
            None,
            &["active".into(), "disabled".into()],
            true,
            true,
        );
        let hooks = hooks(&loaded);
        assert_eq!(hooks.len(), 1);
        assert_eq!(
            hooks[0].source,
            settings::hooks::Source::Plugin("active".into())
        );
        assert_eq!(hooks[0].text, "finish");
    }

    #[test]
    fn a_text_loses_one_byte_order_mark_and_keeps_invalid_bytes_as_replacements() {
        assert_eq!(decoded(b"\xEF\xBB\xBF{}"), "{}");
        assert_eq!(decoded(b"\xEF\xBB\xBF\xEF\xBB\xBF{}"), "\u{FEFF}{}");
        assert_eq!(decoded(b"{\"a\": \"\xFF\"}"), "{\"a\": \"\u{FFFD}\"}");
    }

    #[test]
    fn only_plain_folder_names_are_inside() {
        let root = Path::new("cache");
        assert!(inside(Path::new("cache/m/p/1.0.0"), root));
        assert!(!inside(Path::new("cache"), root));
        assert!(!inside(Path::new("cache/m/../../x"), root));
        assert!(!inside(Path::new("other/m"), root));
    }

    #[test]
    #[cfg(windows)]
    fn a_plugin_dir_key_is_its_folders_name() {
        assert_eq!(folder_key(Path::new(r"D:\w\c10-plugin")), "c10-plugin");
        assert_eq!(folder_key(Path::new(r"D:\w\c10-plugin.zip")), "c10-plugin");
        assert!(within(Path::new(r"D:\W\Plugins\a"), Path::new(r"d:\w")));
        assert!(!within(Path::new(r"D:\wx\a"), Path::new(r"D:\w")));
    }

    /// Makes `link` a link to the folder `target`: a junction on Windows, which needs no
    /// privilege, and a symbolic link elsewhere.
    fn link_folder(target: &Path, link: &Path) {
        #[cfg(windows)]
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .output()
            .is_ok_and(|output| output.status.success());
        #[cfg(not(windows))]
        let made = std::os::unix::fs::symlink(target, link).is_ok();
        assert!(made, "no link at {}", link.display());
    }

    #[test]
    fn a_link_to_a_folder_being_copied_ends_the_copy() {
        let scratch = profile::tests::Scratch::new("copy-cycle");
        let from = scratch.0.join("plugin");
        fs::create_dir_all(from.join("inner")).unwrap();
        fs::write(from.join("inner").join("a.md"), "a").unwrap();
        let elsewhere = scratch.0.join("elsewhere");
        fs::create_dir_all(&elsewhere).unwrap();
        fs::write(elsewhere.join("b.md"), "b").unwrap();
        link_folder(&elsewhere, &from.join("linked"));
        let to = scratch.0.join("copy");
        copy_tree(&from, &to, &mut Vec::new()).unwrap();
        assert_eq!(
            fs::read_to_string(to.join("inner").join("a.md")).unwrap(),
            "a"
        );
        assert_eq!(
            fs::read_to_string(to.join("linked").join("b.md")).unwrap(),
            "b"
        );
        link_folder(&from, &from.join("inner").join("up"));
        let error = copy_tree(&from, &scratch.0.join("again"), &mut Vec::new()).unwrap_err();
        assert!(
            error.to_string().ends_with("links to a folder it is in"),
            "{error}"
        );
    }
}
