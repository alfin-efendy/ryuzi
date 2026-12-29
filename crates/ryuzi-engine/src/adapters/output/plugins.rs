//! Plugins on disk (ADR 0046): reading a plugin folder's manifest, commands, skills, workflows,
//! agents, hook handlers and MCP servers without running any of them; the profile's `plugins/`
//! folder, which holds the marketplaces the user added (`known_marketplaces.json`) and the
//! installed plugins (`installed_plugins.json` and copies in `cache/`); and installing from a
//! marketplace, as the comparator's CLI forms do
//! (fixtures/extensions/plugin-dir-print.json, enabled-plugins-and-disable-all-hooks-print.json,
//! plugin-marketplace-install-remove-120x40.json; evidence 2d8470be-a9e6-41ba-8299-52f8784963d2
//! and 658ce079-33e2-4c9d-bda6-35eca8539af4). A marketplace is read where it lies: a folder or a
//! file of the user's in place, and a fetched one (`marketplaces`) in the profile. A plugin of the
//! first is loaded from there, and any other from its install's copy
//! (plugin-cache-variables-print.json). The plugin files are read as the comparator's runtime reads
//! JSON (`plugin::json`).

mod archive;
mod bundles;
mod command_source;
mod copying;
mod fetch;
pub mod marketplaces;
pub mod remove;
pub mod seeds;

use std::cell::LazyCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR_STR};

use serde_json::{json, Map, Value};

use self::copying::Folder;
use super::settings::{self, Unloadable};
use super::{
    agents, commands, digest, files, instructions, process, profile, safe_mode, workflows,
};
use crate::application::retry::Interrupt;
use crate::domain::agent;
use crate::domain::command::{Command, Origin};
use crate::domain::plugin::command_source::{
    link_refused, revision_text, unaccepted, Offer, Trouble, Unaccepted,
};
use crate::domain::plugin::market::{self, EntrySource};
use crate::domain::plugin::market_source::{self, LinkRefusal};
use crate::domain::plugin::name::{self, Operand, Unbacked};
use crate::domain::plugin::remove as domain_remove;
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
/// turns on, each read from the user's marketplace folder, else from its install's copy, and then
/// those of a seed folder that are on and not installed. A `--plugin-dir` folder that fails to load is reported unless an `enabledPlugins` false hides it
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

/// The plugins of a launch; none in safe mode, the `--plugin-dir` folders included.
fn load_with(
    workspace: &Path,
    data_dir: Option<&Path>,
    dirs: &[String],
    read_extensions: bool,
    trusted: bool,
) -> Inventory {
    if safe_mode::on() {
        return Inventory::default();
    }
    let enabled = settings::enabled_plugins(workspace, data_dir);
    let reading = Reading {
        extensions: read_extensions,
        workflows: workflows::enabled(workspace),
    };
    let mut inventory = Inventory::default();
    let mut seen = HashSet::new();
    for (index, dir) in dirs.iter().enumerate() {
        let root = instructions::normalize(&workspace.join(dir));
        if !seen.insert(root.clone()) {
            continue;
        }
        match read(&root, Source::Inline, format!("inline[{index}]"), reading) {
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
        let root = match found.as_ref().map(|market| market.place(name)) {
            Some(Place::Folder(root)) => Some(root),
            _ => install_path(key, records, workspace),
        };
        let Some(root) = root else {
            continue;
        };
        match read(&root, source, key.clone(), reading) {
            Ok(mut plugin) => {
                plugin.enabled = on;
                inventory.plugins.push(plugin);
            }
            Err(failure) => inventory.failures.push(failure),
        }
    }
    if seeds::folders().is_empty() {
        return inventory;
    }
    let mut seen = HashSet::new();
    let keys = enabled.iter().flat_map(|(_, entries)| entries);
    for key in keys.map(|(key, _)| key) {
        if installed.contains_key(key) || !seen.insert(key) {
            continue;
        }
        let Some((name, market)) = key.rsplit_once('@') else {
            continue;
        };
        let source = Source::Market(market.to_owned());
        let Some(on) = plugin::enabled(&enabled, &source, key, trusted) else {
            continue;
        };
        let copy = Market::known(&known, market).and_then(|found| {
            let entry = found.entry(name)?;
            let root = found.plugin_root(name)?;
            seeds::copy(market, name, version(&root, entry.version, None).as_deref())
        });
        let read = copy.map(|root| read(&root, source, key.clone(), reading));
        if let Some(Ok(mut plugin)) = read {
            plugin.enabled = on;
            inventory.plugins.push(plugin);
        }
    }
    inventory
}

/// Deletes what the session unpacked of its plugins: the last thing a run does.
pub fn end_session() {
    archive::end_session();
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

/// What is read of a plugin beside its commands and skills.
#[derive(Clone, Copy)]
struct Reading {
    /// Its agents, hooks and MCP servers, which only a launch needs.
    extensions: bool,
    /// The commands of its workflows: with workflows off no workflow has one (F12 R67).
    workflows: bool,
}

/// The plugin in `root` from `source`, or why it failed to load, reported as `id`.
fn read(root: &Path, source: Source, id: String, reading: Reading) -> Result<Plugin, Failure> {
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
    if reading.workflows {
        let workflows = workflows::plugin_commands(root).into_iter();
        commands.extend(workflows.map(|command| plugin::command(&name, command)));
    }
    let (agents, hooks, servers) = if reading.extensions {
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

/// The folder of everything about plugins: the profile's `plugins` folder, or the one
/// `RYUZI_PLUGIN_CACHE_DIR` names (fixtures/extensions/plugin-cache-variables-print.json,
/// cache-dir*).
pub fn plugins_dir(data_dir: &Path) -> PathBuf {
    match std::env::var("RYUZI_PLUGIN_CACHE_DIR") {
        Ok(dir) if !dir.is_empty() => from_home(&dir),
        _ => data_dir.join("plugins"),
    }
}

/// `path` with a `~` at its start as the home folder.
fn from_home(path: &str) -> PathBuf {
    let rest = path.strip_prefix('~').filter(|rest| {
        rest.is_empty() || rest.starts_with('/') || (cfg!(windows) && rest.starts_with('\\'))
    });
    match (rest, profile::home_dir()) {
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches(['/', '\\'])),
        _ => PathBuf::from(path),
    }
}

/// Whether an installed plugin's copy is a zip file.
fn zip_cache() -> bool {
    fetch::is_on("RYUZI_PLUGIN_USE_ZIP_CACHE")
}

/// The copy that a session in `workspace` loads of the plugin `key`: of its `records` in
/// `installed_plugins.json`, the first whose copy is there of those that are managed, the user's,
/// this project's or another folder's of its git repository
/// (fixtures/extensions/plugin-install-edges-print.json, load-*). One that is a zip file is
/// unpacked for this session.
fn install_path(key: &str, records: &Value, workspace: &Path) -> Option<PathBuf> {
    let records = records.as_array()?.iter();
    let repository = LazyCell::new(|| files::common_directory(workspace));
    let same =
        |project: &Path| repository.is_some() && files::common_directory(project) == *repository;
    let here = records.filter(|record| {
        let text = |member: &str| record.get(member).and_then(Value::as_str);
        is_here(record, workspace)
            || text("scope") == Some("managed")
            || text("projectPath").is_some_and(|project| same(Path::new(project)))
    });
    let mut copies = here.filter_map(|record| record.get("installPath")?.as_str());
    copies.find_map(|path| {
        let path = PathBuf::from(path);
        if path.is_file() && path.extension() == Some("zip".as_ref()) {
            return archive::for_session(key, &path).ok();
        }
        Some(path).filter(|path| path.is_dir())
    })
}

/// Whether the install `record` is the user's, or of the project in `workspace`.
fn is_here(record: &Value, workspace: &Path) -> bool {
    let text = |member: &str| record.get(member).and_then(Value::as_str);
    text("scope") == Some(Scope::User.name())
        || text("projectPath").is_some_and(|project| Path::new(project) == workspace)
}

/// Whether the install `record` is of `scope`, and of the project at the path `project` when the
/// scope is not the user's.
fn is_of(record: &Value, scope: Scope, project: &str) -> bool {
    let text = |member: &str| record.get(member).and_then(Value::as_str);
    text("scope") == Some(scope.name())
        && (scope == Scope::User || text("projectPath") == Some(project))
}

/// A marketplace the user added: where its entries' folders start, and its manifest.
pub struct Market {
    location: PathBuf,
    manifest: Value,
    holds: Holds,
}

/// What a marketplace's entries may name of its folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holds {
    /// The user's own folder, which its plugins load from.
    Own,
    /// A fetched folder, whose manifest too may not lead out of it.
    Fetched,
    /// A downloaded file, which has no folder.
    Nothing,
}

/// Where a session loads an installed plugin from.
enum Place {
    /// The user's marketplace folder, whose edits count.
    Folder(PathBuf),
    /// The copy that the install made.
    Copy,
    /// The marketplace does not have it any more.
    Gone,
}

impl Market {
    /// The marketplace `name` of `known_marketplaces.json`'s entries `known`, if its manifest
    /// reads. A downloaded one is a file.
    pub fn known(known: &Map<String, Value>, name: &str) -> Option<Market> {
        let entry = known.get(name)?;
        let location = PathBuf::from(entry.get("installLocation")?.as_str()?);
        let source = |key: &str| entry.get("source")?.get(key)?.as_str();
        let holds = match source("source") {
            Some("directory" | "file") => Holds::Own,
            Some("url") => Holds::Nothing,
            _ => Holds::Fetched,
        };
        let file = match source("source") {
            Some("file") => source("path").map(PathBuf::from)?,
            _ if location.is_file() => location.clone(),
            _ => manifest_path(&location, "marketplace.json"),
        };
        if holds == Holds::Fetched && !stays_in(&file, &location) {
            return None;
        }
        let manifest = read_json(&file)?;
        Some(Market {
            location,
            manifest,
            holds,
        })
    }

    /// Whether the plugin folder `root` of an entry may be read.
    fn offers(&self, root: &Path) -> bool {
        match self.holds {
            Holds::Own | Holds::Fetched => !root.exists() || stays_in(root, &self.location),
            Holds::Nothing => false,
        }
    }

    /// Where a session loads the plugin `name` from.
    fn place(&self, name: &str) -> Place {
        let in_folder = |entry: &market::Entry| matches!(entry.source, EntrySource::Path { .. });
        match self.entry(name) {
            None => Place::Gone,
            Some(entry) if self.holds == Holds::Own && in_folder(&entry) => {
                self.plugin_root(name).map_or(Place::Gone, Place::Folder)
            }
            Some(_) => Place::Copy,
        }
    }

    /// What the marketplace holds now, as the acceptance of a command names it: the commit of a
    /// checkout, else its manifest and the `package.json` beside it.
    fn revision(&self) -> String {
        let commit = match self.holds {
            Holds::Fetched => fetch::head_commit(&self.location),
            _ => None,
        };
        if let Some(commit) = commit {
            return format!("git:{commit}");
        }
        let package = read_json(&self.location.join("package.json"));
        let text = revision_text(&self.manifest, package.as_ref());
        format!("sha256:{}", digest::sha256_hex(text.as_bytes()))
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
            EntrySource::Path { parts, trailing } => Some(self.folder(&parts, trailing))
                .filter(|root| root.is_dir() && self.offers(root)),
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
    /// The command of the entry was not run, or came to nothing.
    Command(Trouble),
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
    /// Git may not be given the address: why.
    Address(String),
    /// Fetching the marketplace failed: what to tell, and the result line's code when the failure
    /// has one of its own.
    Fetch {
        words: String,
        code: Option<&'static str>,
    },
    /// The user stopped the command.
    Interrupted,
    /// `--sparse` is given for a source of this kind, which is not checked out.
    NotSparse(String),
    /// The word has a '/' but is no `owner/repo`.
    NotShorthand(String),
    /// The user settings declare the marketplace from another source.
    Declared(String),
    /// The settings list `listed`, the marketplace `name` itself or one it would share a folder
    /// with, from another source, `from`, and an install link may not add it.
    Listed {
        name: String,
        listed: String,
        from: String,
    },
    /// A marketplace of this name is already added from another source, `from`, and an install link
    /// may not replace it; `same_address` when only what is fetched of it differs.
    NameTaken {
        name: String,
        from: String,
        same_address: bool,
    },
    /// The marketplace `name` would share a folder with the marketplace `other`.
    NameCollides { name: String, other: String },
    /// The marketplace to refresh is not added; the ones that are.
    NoSuchMarket { name: String, known: Vec<String> },
    /// The marketplace `name` could not be refreshed.
    Refresh { name: String, why: Box<Refusal> },
    /// The seed folder holds the marketplace, which nothing refreshes.
    Seeded(PathBuf, String),
    /// The seed folder holds the marketplace, which would be back at the next session.
    SeededStays(PathBuf, String),
    /// The marketplace's source is of a kind that nothing refreshes.
    NotRefreshable,
    /// The folder or file the marketplace was added from is not there any more.
    Gone(PathBuf),
    /// The refreshed source `from` holds no marketplace any more, or no valid one: `why`.
    NoLongerAMarketplace {
        name: String,
        from: String,
        why: Option<Box<Refusal>>,
    },
    /// The marketplace to remove is not added.
    NotAdded(String),
    /// The marketplace to remove is not declared in the settings of `scope`.
    NotDeclared { name: String, scope: Scope },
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

/// The name of the added marketplace an install link's `source` would reuse, if one is added from
/// it. Nothing is written.
pub fn linked_marketplace(source: &str) -> Result<Option<String>, Refusal> {
    added_from(&market_source::link(source).map_err(Refusal::Link)?)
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

/// The entry of an added marketplace that an operand names.
struct Candidate {
    name: String,
    market: String,
    entry: market::Entry,
    from: Market,
}

impl Candidate {
    /// The entry that `operand` names in the marketplaces of the `plugins` folder `folder`.
    fn find(folder: &Path, operand: &str) -> Result<Candidate, Refusal> {
        let (name, market) = match name::operand(operand) {
            Operand::Unbacked(kind) => {
                let skills = skills_folder().unwrap_or_default();
                return Err(Refusal::Unbacked { kind, skills });
            }
            Operand::Plugin { name, market } => (name, market),
        };
        let known = known_marketplaces(&folder.join("known_marketplaces.json"))?;
        let of = |market: &String| {
            let from = Market::known(&known, market)?;
            Some((market.clone(), from.entry(&name)?, from))
        };
        let found = match &market {
            Some(market) => of(market),
            None => known.keys().find_map(of),
        };
        match (found, market) {
            (Some((market, entry, from)), _) => Ok(Candidate {
                name,
                market,
                entry,
                from,
            }),
            (None, Some(market)) => Err(Refusal::NotFound {
                plugin: name,
                market,
            }),
            (None, None) => Err(Refusal::NotFoundAnywhere(name)),
        }
    }

    fn key(&self) -> String {
        format!("{}@{}", self.name, self.market)
    }
}

/// The records of the plugin `key` in the object of `installed_plugins.json`.
fn records_of<'a>(installed: &'a Map<String, Value>, key: &str) -> &'a [Value] {
    installed
        .get("plugins")
        .and_then(|plugins| plugins.get(key)?.as_array())
        .map_or(&[], Vec::as_slice)
}

/// The commands that installed what `records` say.
fn commands_of(records: &[Value]) -> impl Iterator<Item = &str> {
    records
        .iter()
        .filter_map(|record| record.get("sourceCommand")?.as_str())
}

/// Those of `records`, which the plugins folder `folder` holds, whose acceptance of a command
/// counts for work in `workspace`: none when a project or another computer can have brought them
/// (fixtures/extensions/plugin-install-edges-print.json, command-again-in-workspace*).
fn trusted<'a>(records: &'a [Value], folder: &Path, workspace: &Path) -> &'a [Value] {
    let named = workspace.join(folder);
    let place = match command_source::local(&named) {
        Ok(Some(place)) if !command_source::is_network(&named.to_string_lossy()) => place,
        _ => return &[],
    };
    let local = |path: &Path| command_source::local(path).ok().flatten();
    let profile = profile::data_dir().and_then(|profile| local(&profile));
    if profile.is_some_and(|profile| within(&place, &profile)) {
        return records;
    }
    let apart = |folder: &Path, work: &Path| !within(folder, work) && !within(work, folder);
    let work = local(workspace).unwrap_or_else(|| workspace.to_path_buf());
    match apart(&place, &work) && apart(&named, workspace) {
        true => records,
        false => &[],
    }
}

/// What a person is told or asked before the install of a plugin whose entry names a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Review {
    /// Nothing: the entry names no command, an install accepted the command, or the install is
    /// refused whatever a person says.
    Nothing,
    /// The plugin `key` is installed at the scope, by another command when `other`, and the entry's
    /// command was not accepted.
    Installed { key: String, other: bool },
    /// The command is not run.
    Refused(Trouble),
    /// Whether the command may run; `changed` when an install accepted another one. `sha256` is
    /// what `--accept-command` names it by.
    Ask {
        offer: Offer,
        sha256: String,
        changed: bool,
    },
}

/// What the install of `operand` at `scope` in `workspace` has to have accepted first.
pub fn review(workspace: &Path, operand: &str, scope: Scope) -> Review {
    let Some(folder) = profile::data_dir().as_deref().map(plugins_dir) else {
        return Review::Nothing;
    };
    let Ok(found) = Candidate::find(&folder, operand) else {
        return Review::Nothing;
    };
    let EntrySource::Command(source) = &found.entry.source else {
        return Review::Nothing;
    };
    let installed = match installed_plugins(&folder.join("installed_plugins.json")) {
        Ok(file) if name::is_id_part(&found.name) => file.object,
        _ => return Review::Nothing,
    };
    let key = found.key();
    let records = records_of(&installed, &key);
    let trusted = trusted(records, &folder, workspace);
    let accepted = commands_of(trusted).any(|command| command == source.command);
    let changed = !accepted && commands_of(trusted).next().is_some();
    let project = workspace.display().to_string();
    if records.iter().any(|record| is_of(record, scope, &project)) {
        let other = commands_of(records).next().is_some();
        return match accepted {
            true => Review::Nothing,
            false => Review::Installed { key, other },
        };
    }
    if source.link {
        return Review::Refused(link_refused());
    }
    if accepted {
        return Review::Nothing;
    }
    let offer = Offer {
        key,
        command: source.command.clone(),
        revision: found.from.revision(),
    };
    Review::Ask {
        sha256: digest::sha256_hex(offer.text().as_bytes()),
        offer,
        changed,
    }
}

/// What `plugin install` is asked for.
#[derive(Debug, Clone, Copy)]
pub struct Install<'a> {
    /// `{plugin}@{market}`, or `{plugin}` from the first marketplace the user added that offers it.
    pub operand: &'a str,
    pub scope: Scope,
    /// The command that a person accepted for this install.
    pub accepted: Option<&'a str>,
}

/// What `plugin install` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    /// The plugin `key` is installed. `ignored` is the scope's settings file when it does not load
    /// after the change, and why: it does not enable the plugin. `said` is what the command that
    /// made the plugin said on stderr.
    New {
        key: String,
        ignored: Option<(PathBuf, Unloadable)>,
        said: Option<String>,
    },
    /// The plugin `key` was already installed at the scope; nothing changed. `root` is the folder
    /// of the user's it loads from, if it does; `recorded` the version its install recorded, and
    /// `available` the version its marketplace has now, if it has one (evidence
    /// 23f61f70-2f68-4074-b55f-cbc682e4957f: f02, e38; 1f29efce-6959-4b90-8109-ce8517823f23: g12,
    /// g13, g14; fixtures/extensions/plugin-install-options-print.json, again-*).
    Again {
        key: String,
        root: Option<PathBuf>,
        recorded: Option<String>,
        available: Option<String>,
    },
}

/// What an install copies.
struct Copied {
    root: PathBuf,
    version: Option<String>,
    commit: Option<String>,
    /// The command that made the folder, and what it said.
    command: Option<(String, Option<String>)>,
}

/// Installs a plugin in `workspace`: a copy goes to `cache/{market}/{plugin}/{version}`
/// (`plugin::cache_folder`), `installed_plugins.json` records it, and the scope's settings file
/// enables it. Every refusal comes before anything is written, and the command of an entry runs
/// only once it is accepted, by `asked.accepted` or by an earlier install, and nothing else can
/// refuse the install any more.
/// A nonempty manifest version wins over the marketplace entry's version, even when it is
/// only whitespace (measured on 2026-12-14, ticket 42).
/// An `installed_plugins.json` that is not a JSON object whose `plugins` is an object is kept as
/// `installed_plugins.unreadable.{date}.{digest}.kept` and replaced by one with only this install
/// (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B; 658ce079-33e2-4c9d-bda6-35eca8539af4,
/// groups c and d).
pub fn install(workspace: &Path, asked: &Install, stop: &Interrupt) -> Result<Installed, Refusal> {
    let scope = asked.scope;
    let folder = profile::data_dir()
        .as_deref()
        .map(plugins_dir)
        .ok_or_else(no_profile)?;
    let found = Candidate::find(&folder, asked.operand)?;
    let key = found.key();
    let root = match &found.entry.source {
        EntrySource::Path { parts, trailing } => Some(found.from.folder(parts, *trailing)),
        EntrySource::Command(_) => None,
        EntrySource::Invalid(words) => return Err(Refusal::EntryInvalid(words.clone())),
        EntrySource::Outside => return Err(Refusal::EntryOutside(key)),
        EntrySource::Elsewhere => return Err(Refusal::EntryElsewhere(key)),
    };
    if root.as_ref().is_some_and(|root| !found.from.offers(root)) {
        return Err(Refusal::EntryOutside(key));
    }
    if !name::is_id_part(&found.name) {
        return Err(Refusal::PluginNotAnId(key));
    }
    let installed_file = folder.join("installed_plugins.json");
    let InstalledFile {
        object: mut installed,
        unreadable,
    } = installed_plugins(&installed_file)?;
    let project = workspace.display().to_string();
    let same = |record: &Value| is_of(record, scope, &project);
    let records = records_of(&installed, &key);
    let described = root.map(|root| {
        let commit = fetch::repository_commit(&root);
        let version = version(&root, found.entry.version.clone(), commit.as_deref());
        Copied {
            root,
            version,
            commit,
            command: None,
        }
    });
    if let Some(record) = records.iter().find(|record| same(record)) {
        let recorded = record.get("version").and_then(Value::as_str);
        let in_place = found.from.holds == Holds::Own;
        return Ok(Installed::Again {
            key,
            recorded: recorded.map(str::to_owned),
            available: described.as_ref().and_then(|origin| origin.version.clone()),
            root: described.filter(|_| in_place).map(|origin| origin.root),
        });
    }
    let settings_file = settings::scope_file(scope, workspace).ok_or_else(no_profile)?;
    settings::changeable(&settings_file)
        .map_err(|error| settings_refusal(error, settings_file.clone()))?;
    let origin = match (described, &found.entry.source) {
        (Some(origin), _) => origin,
        (None, EntrySource::Command(source)) => {
            if source.link {
                return Err(Refusal::Command(link_refused()));
            }
            let records = trusted(records, &folder, workspace);
            let mut accepted = commands_of(records).chain(asked.accepted);
            if !accepted.any(|command| command == source.command) {
                let state = match (asked.accepted, records) {
                    (Some(shown), _) => Unaccepted::Shown(shown),
                    (None, []) => Unaccepted::New,
                    (None, _) => Unaccepted::Recorded {
                        other: commands_of(records).next().is_some(),
                    },
                };
                return Err(Refusal::Command(unaccepted(&key, &source.command, &state)));
            }
            let made = command_source::produce(source, workspace, stop)?;
            let place = place(&folder, &found.market, &found.name);
            let copied = Folder::new(&made.folder, &made.folder, &place).map_err(refusal)?;
            let digest = command_source::digest(&copied)?;
            Copied {
                version: Some(match manifest_version(&made.folder) {
                    Some(version) => format!("{version}-{digest}"),
                    None => digest,
                }),
                root: made.folder,
                commit: None,
                command: Some((source.command.clone(), made.said)),
            }
        }
        (None, _) => return Err(Refusal::EntryElsewhere(key)),
    };
    // The comparator's copy says why it cannot read the entry's folder (evidence
    // 23f61f70-2f68-4074-b55f-cbc682e4957f: e32, f08).
    match fs::metadata(&origin.root) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(Refusal::SourceNotFolder(origin.root)),
        Err(_) => return Err(Refusal::SourceMissing(origin.root)),
    }
    if stop.is_set() {
        return Err(Refusal::Interrupted);
    }
    let bound = match origin.command {
        Some(_) => &origin.root,
        None => &found.from.location,
    };
    let cache = copy_to_cache(
        &folder,
        &origin.root,
        bound,
        &found.market,
        &found.name,
        origin.version.as_deref(),
    )?;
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
        "version": origin.version.as_deref().unwrap_or("unknown"),
        "installedAt": now,
        "lastUpdated": now,
    });
    if let Some(commit) = origin.commit {
        record["gitCommitSha"] = commit.into();
    }
    if scope != Scope::User {
        record["projectPath"] = Value::from(project.as_str());
    }
    let mut said = None;
    if let Some((command, words)) = origin.command {
        record["sourceCommand"] = command.into();
        record["sourceProducerPath"] = origin.root.display().to_string().into();
        said = words;
    }
    installed.insert("version".into(), Value::from(2));
    let plugins = installed
        .entry("plugins")
        .or_insert_with(|| Value::Object(Map::new()));
    if let Some(plugins) = plugins.as_object_mut() {
        // The records already there are written in the comparator's order of members, where the
        // new one is not (fixtures/extensions/plugin-install-options-print.json, scope-all-three).
        let known = plugins.values_mut().filter_map(Value::as_array_mut);
        for record in known.flatten().filter_map(Value::as_object_mut) {
            if let Some(path) = record.shift_remove("projectPath") {
                let at = usize::from(record.contains_key("scope"));
                record.shift_insert(at, "projectPath".into(), path);
            }
        }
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
    // Where a session loads the plugin from.
    let loaded = match found.from.place(&found.name) {
        Place::Folder(root) => root,
        _ if cache.is_dir() => cache,
        _ => origin.root,
    };
    bundles::unpack(&folder, &loaded, &key);
    Ok(Installed::New {
        key,
        ignored: unloadable.map(|why| (settings_file, why)),
        said,
    })
}

/// The version of the plugin in `root`: its manifest's, unless that is empty, else its entry's
/// (evidence 1f29efce-6959-4b90-8109-ce8517823f23: g10, g11), else the start of the `commit` its
/// repository is at (fixtures/extensions/plugin-install-options-print.json, version-git-*).
fn version(root: &Path, entry: Option<String>, commit: Option<&str>) -> Option<String> {
    manifest_version(root)
        .or(entry)
        .or_else(|| commit?.get(..12).map(str::to_owned))
}

fn manifest_version(root: &Path) -> Option<String> {
    read_json(&manifest_path(root, "plugin.json"))
        .and_then(|manifest| Some(manifest.get("version")?.as_str()?.to_owned()))
        .filter(|version| !version.is_empty())
}

/// The folder for the copies of the plugin `name` of `market`, in the cache of the `plugins` folder
/// `folder`.
fn place(folder: &Path, market: &str, name: &str) -> PathBuf {
    let [market, name, _] = plugin::cache_folder(market, name, None);
    folder.join("cache").join(market).join(name)
}

/// Copies the plugin in `root` to its place in the cache of the `plugins` folder `folder`: a folder,
/// or a zip file with `RYUZI_PLUGIN_USE_ZIP_CACHE`. Nothing in it comes from outside of `bound`.
fn copy_to_cache(
    folder: &Path,
    root: &Path,
    bound: &Path,
    market: &str,
    name: &str,
    version: Option<&str>,
) -> Result<PathBuf, Refusal> {
    let cache_root = folder.join("cache");
    let zip = zip_cache();
    let place = place(folder, market, name);
    let [_, _, mut version] = plugin::cache_folder(market, name, version);
    if zip {
        version += ".zip";
    }
    let cache = place.join(version);
    if !inside(&cache, &cache_root) {
        return Err(Refusal::Io(format!(
            "{} is outside {}",
            cache.display(),
            cache_root.display()
        )));
    }
    let plugin = Folder::new(root, bound, &place).map_err(refusal)?;
    let write = |staging: &Path| {
        if !zip {
            return plugin.copy(staging);
        }
        let files = staging.with_extension("files");
        let _ = fs::remove_dir_all(&files);
        let written = plugin
            .copy(&files)
            .and_then(|()| archive::write(&files, staging));
        let _ = fs::remove_dir_all(&files);
        written
    };
    replace(&cache, write).map_err(refusal)?;
    Ok(cache)
}

/// Updates the plugins installed from the marketplace `market` to the version it has now, as the
/// automatic pass does (fixtures/extensions/plugin-autoupdate-print.json, auto-force-long, and
/// plugin-marketplace-edges-print.json, auto-scopes-long): for the user and for the project in
/// `workspace`. A plugin that cannot be updated stays as it is.
fn update_installed(folder: &Path, market: &str, workspace: &Path) {
    let known = known_marketplaces(&folder.join("known_marketplaces.json")).unwrap_or_default();
    let Some(found) = Market::known(&known, market) else {
        return;
    };
    let installed = changeable_records(folder).unwrap_or_default();
    let plugins = installed.get("plugins").and_then(Value::as_object);
    let mut copies = Vec::new();
    for (key, records) in plugins.into_iter().flatten() {
        let Some((name, _)) = key.rsplit_once('@').filter(|(_, from)| *from == market) else {
            continue;
        };
        let (Some(root), Some(entry)) = (found.plugin_root(name), found.entry(name)) else {
            continue;
        };
        let commit = fetch::repository_commit(&root);
        let version = version(&root, entry.version, commit.as_deref());
        let wanted = version.as_deref().unwrap_or("unknown");
        let mut records = records.as_array().into_iter().flatten();
        let outdated = records.any(|record| is_outdated(record, wanted, workspace));
        if !outdated || !name::is_id_part(name) {
            continue;
        }
        let bound = &found.location;
        let copy = copy_to_cache(folder, &root, bound, market, name, version.as_deref());
        if let Ok(path) = copy {
            copies.push(NewCopy {
                key: key.clone(),
                version: wanted.to_owned(),
                path,
            });
        }
    }
    if !copies.is_empty() {
        let commit = fetch::repository_commit(&found.location);
        renew_records(folder, &copies, commit.as_deref(), workspace);
    }
}

/// The cache's copy of the version a plugin has in its marketplace now.
struct NewCopy {
    key: String,
    version: String,
    path: PathBuf,
}

/// Whether `record` is of the user or of the project in `workspace`, and of another version than
/// `wanted`.
fn is_outdated(record: &Value, wanted: &str, workspace: &Path) -> bool {
    let version = record.get("version").and_then(Value::as_str);
    is_here(record, workspace) && version.is_some_and(|version| version != wanted)
}

/// The records of the profile's plugins folder `folder`, when they can be changed.
fn changeable_records(folder: &Path) -> Option<Map<String, Value>> {
    let InstalledFile { object, unreadable } =
        installed_plugins(&folder.join("installed_plugins.json")).ok()?;
    (unreadable.is_none() && domain_remove::newer(&object).is_none()).then_some(object)
}

/// Points the outdated records of the plugins of `copies` at them. The records are read here, not
/// before the copies were made, which takes long enough for another run to install or remove a
/// plugin. A record keeps when it was installed, and a copy that no record names gets the
/// `.orphaned_at` mark.
fn renew_records(folder: &Path, copies: &[NewCopy], commit: Option<&str>, workspace: &Path) {
    let Some(mut installed) = changeable_records(folder) else {
        return;
    };
    let Some(plugins) = installed.get_mut("plugins").and_then(Value::as_object_mut) else {
        return;
    };
    let mut unused: Vec<PathBuf> = copies.iter().map(|copy| copy.path.clone()).collect();
    for copy in copies {
        let records = plugins.get_mut(&copy.key).and_then(Value::as_array_mut);
        for record in records.into_iter().flatten() {
            if !is_outdated(record, &copy.version, workspace) {
                continue;
            }
            let old = record.get("installPath").and_then(Value::as_str);
            unused.extend(old.map(PathBuf::from));
            record["installPath"] = copy.path.display().to_string().into();
            record["version"] = copy.version.as_str().into();
            record["lastUpdated"] = process::iso_time(process::now_ms()).into();
            if let Some(commit) = commit {
                record["gitCommitSha"] = commit.into();
            }
        }
    }
    if write_json(&folder.join("installed_plugins.json"), &installed).is_err() {
        return;
    }
    if let Some(table) = installed.get("plugins").and_then(Value::as_object) {
        for copy in &unused {
            remove::mark_unused(folder, table, copy);
        }
    }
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

/// Whether `path`, which is there, is in the folder `root` once every link is followed.
fn stays_in(path: &Path, root: &Path) -> bool {
    match (fs::canonicalize(path), fs::canonicalize(root)) {
        (Ok(path), Ok(root)) => path.starts_with(root),
        (Err(error), _) => error.kind() == io::ErrorKind::NotFound,
        _ => false,
    }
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

/// Makes `to` what `write` writes: it is written beside it first, and only a complete one takes the
/// place of what was there, stale files and all.
fn replace(to: &Path, write: impl Fn(&Path) -> io::Result<()>) -> io::Result<()> {
    let (Some(parent), Some(name)) = (to.parent(), to.file_name()) else {
        return Err(io::Error::other("no folder to install into"));
    };
    fs::create_dir_all(parent)?;
    let mut staging = name.to_os_string();
    staging.push(format!(".{}.partial", std::process::id()));
    let staging = parent.join(staging);
    let clear = || {
        let _ = fs::remove_dir_all(&staging);
        let _ = fs::remove_file(&staging);
    };
    clear();
    if let Err(error) = write(&staging) {
        clear();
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

    /// F12 R67, R80 (ADR 0097): at launch and at each reload of the shell's commands, a loaded
    /// plugin's workflow is one of its commands, whose prompt asks for the workflow by its
    /// qualified name; a plugin turned off has none, and none has one while workflows are off.
    #[test]
    fn a_loaded_plugins_workflows_are_commands_while_workflows_are_on() {
        let scratch = profile::tests::Scratch::new("workflow-plugins");
        let write = |path: &str, text: &str| {
            let path = scratch.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let script = "export const meta = { name: 'build', description: 'Build it' };\nreturn 1;\n";
        write("active/workflows/build.js", script);
        write("active/commands/plain.md", "Plain.\n");
        write("disabled/workflows/build.js", script);
        let settings = |more: &str| {
            let enabled = r#""enabledPlugins":{"disabled@inline":false}"#;
            write(settings::PROJECT_FILE, &format!("{{{enabled}{more}}}"));
        };
        let dirs = ["active".to_owned(), "disabled".to_owned()];
        let named = |commands: Vec<Command>| -> Vec<String> {
            commands.into_iter().map(|command| command.name).collect()
        };

        settings("");
        let loaded = load_with(&scratch.0, None, &dirs, true, true);
        assert_eq!(loaded.roots().len(), 1);
        let commands = loaded.commands();
        let file = commands[1].file.as_ref().unwrap();
        assert_eq!(commands[1].description, "(active) Build it");
        assert_eq!(file.workflow.as_ref().unwrap().name, "active:build");
        assert!(file.user_invocable && file.model_invocable);
        assert_eq!(named(commands), ["active:plain", "active:build"]);
        let reloaded = prompt_commands(&scratch.0, None, &dirs);
        assert_eq!(named(reloaded), ["active:plain", "active:build"]);

        settings(r#","disableWorkflows":true"#);
        let off = prompt_commands(&scratch.0, None, &dirs);
        assert_eq!(named(off), ["active:plain"]);
    }

    #[test]
    fn a_text_loses_one_byte_order_mark_and_keeps_invalid_bytes_as_replacements() {
        assert_eq!(decoded(b"\xEF\xBB\xBF{}"), "{}");
        assert_eq!(decoded(b"\xEF\xBB\xBF\xEF\xBB\xBF{}"), "\u{FEFF}{}");
        assert_eq!(decoded(b"{\"a\": \"\xFF\"}"), "{\"a\": \"\u{FFFD}\"}");
    }

    #[test]
    fn an_update_keeps_what_other_runs_did_while_it_copied() {
        let scratch = profile::tests::Scratch::new("renewed-records");
        let folder = &scratch.0;
        let cache = |plugin: &str, version: &str| {
            let path = folder.join("cache/m").join(plugin).join(version);
            fs::create_dir_all(&path).unwrap();
            path
        };
        let record = |plugin: &str, version: &str, project: Option<&str>| {
            let path = cache(plugin, version).display().to_string();
            let mut record = json!({
                "scope": "user", "installPath": path, "version": version, "installedAt": "then"
            });
            if let Some(project) = project {
                record["scope"] = "project".into();
                record["projectPath"] = project.into();
            }
            record
        };
        // As it is once another run installed `b` and uninstalled `c`.
        let installed = json!({"version": 2, "plugins": {
            "a@m": [
                record("a", "1.0.0", None),
                record("a", "1.0.0", Some("here")),
                record("a", "0.9.0", Some("elsewhere")),
            ],
            "b@m": [record("b", "1.0.0", None)],
        }});
        let file = folder.join("installed_plugins.json");
        write_json(&file, installed.as_object().unwrap()).unwrap();
        let copies = ["a", "c"].map(|plugin| NewCopy {
            key: format!("{plugin}@m"),
            version: "2.0.0".into(),
            path: cache(plugin, "2.0.0"),
        });
        renew_records(folder, &copies, Some("abc"), Path::new("here"));
        let plugins = changeable_records(folder).unwrap()["plugins"].clone();
        let records = plugins["a@m"].as_array().unwrap();
        let versions: Vec<&Value> = records.iter().map(|record| &record["version"]).collect();
        assert_eq!(versions, ["2.0.0", "2.0.0", "0.9.0"]);
        assert_eq!(records[0]["installedAt"], "then");
        assert_eq!(records[0]["gitCommitSha"], "abc");
        assert_eq!(plugins["b@m"], installed["plugins"]["b@m"]);
        assert!(plugins.get("c@m").is_none());
        let marked = |plugin: &str, version: &str| {
            let mark = cache(plugin, version).join(".orphaned_at");
            mark.is_file()
        };
        assert!(marked("a", "1.0.0") && marked("c", "2.0.0"));
        assert!(!marked("a", "2.0.0") && !marked("a", "0.9.0") && !marked("b", "1.0.0"));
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
}
