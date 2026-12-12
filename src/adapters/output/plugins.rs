//! Plugins on disk (ADR 0046): reading a plugin folder's manifest, commands, skills, agents, hook
//! handlers and MCP servers without running any of them; the profile's `plugins/` folder, which
//! holds the marketplaces the user added (`known_marketplaces.json`) and the installed plugins
//! (`installed_plugins.json` and copies in `cache/`); and adding a directory marketplace and
//! installing from it, as the comparator's CLI forms do
//! (fixtures/extensions/plugin-dir-print.json, enabled-plugins-and-disable-all-hooks-print.json,
//! plugin-marketplace-install-remove-120x40.json; evidence 2d8470be-a9e6-41ba-8299-52f8784963d2).
//! Nothing is fetched: a directory marketplace is read where it lies. The plugin files are read
//! as the comparator's runtime reads JSON (`plugin::json`).

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use serde_json::{json, Map, Value};

use super::{
    agents, commands, credentials, front_matter, instructions, process, profile, settings,
};
use crate::domain::command::{Command, Origin};
use crate::domain::plugin::{
    self, json as engine, Enabled, Failure, Inventory, Plugin, Refusal, Scope, Source,
};

/// The manifest folder of a plugin or a marketplace (ADR 0046).
const MANIFEST_FOLDER: &str = ".ryuzi-plugin";

/// The deepest folder an install copies, counted from the plugin's folder; a deeper one, as a
/// link to a folder above it makes, ends the install.
const DEEPEST_COPY: usize = 64;

/// The plugins a launch in `workspace` loads: those of the `--plugin-dir` options `dirs`, unless
/// an `enabledPlugins` value turns one off, then the installed ones an `enabledPlugins` value
/// turns on, each read from its marketplace's folder, else from its install's copy. Nothing is
/// written: the comparator makes a plugin's `data/{name}-{market}` folder only when one of its
/// hooks runs (evidence 8460b317-c0a0-413d-bac5-98d350b3115f), which is P30's.
pub fn load(workspace: &Path, dirs: &[String]) -> Inventory {
    let enabled = settings::enabled_plugins(workspace);
    let mut inventory = Inventory::default();
    for (index, dir) in dirs.iter().enumerate() {
        let root = instructions::normalize(&workspace.join(dir));
        let found = read(&root, Source::Inline, format!("inline[{index}]"));
        take(&mut inventory, found, |plugin| {
            plugin::enabled(&enabled, &plugin.source, &plugin.key())
        });
    }
    let folder = plugins_dir();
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
        let Some(on) = plugin::enabled(&enabled, &source, key) else {
            continue;
        };
        let found = markets
            .entry(market)
            .or_insert_with(|| Market::known(&known, market));
        let root = found.as_ref().and_then(|market| market.plugin_root(name));
        let Some(root) = root.or_else(|| install_path(records)) else {
            continue;
        };
        take(&mut inventory, read(&root, source, key.clone()), |_| {
            Some(on)
        });
    }
    inventory
}

/// Adds what reading a plugin `found` to `inventory`: the plugin, when `enabled` says what
/// enables it, or why it failed to load.
fn take(
    inventory: &mut Inventory,
    found: Option<Result<Plugin, Failure>>,
    enabled: impl FnOnce(&Plugin) -> Option<Enabled>,
) {
    match found {
        Some(Ok(mut plugin)) => {
            if let Some(on) = enabled(&plugin) {
                plugin.enabled = on;
                inventory.plugins.push(plugin);
            }
        }
        Some(Err(failure)) => inventory.failures.push(failure),
        None => {}
    }
}

/// The plugin in `root` from `source`, or why it failed to load, reported as `id`; `None` for a
/// folder that is not there.
fn read(root: &Path, source: Source, id: String) -> Option<Result<Plugin, Failure>> {
    if !root.is_dir() {
        return None;
    }
    let folder = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let manifest_file = root.join(MANIFEST_FOLDER).join("plugin.json");
    let manifest = match fs::read(&manifest_file) {
        Ok(bytes) => match engine::parse(&decoded(&bytes)) {
            Ok(manifest) => manifest,
            Err(detail) => {
                let shown = manifest_file.display().to_string();
                let failure = Failure::corrupt_manifest(id, &folder, &shown, &detail, root.into());
                return Some(Err(failure));
            }
        },
        Err(_) => Value::Null,
    };
    let text = |key: &str| Some(manifest.get(key)?.as_str()?.to_owned());
    let name = text("name").unwrap_or(folder);
    let mut commands: Vec<_> = commands::read_folder(&root.join("commands"), Origin::Plugin)
        .into_iter()
        .map(|command| plugin::command(&name, command))
        .collect();
    commands.extend(skills(&root.join("skills"), &name));
    let agents = agents::read_folder(&root.join("agents"))
        .into_iter()
        .map(|agent| plugin::agent(&name, agent))
        .collect();
    Some(Ok(Plugin {
        version: text("version"),
        root: root.to_path_buf(),
        source,
        commands,
        agents,
        hooks: hook_handlers(&root.join("hooks").join("hooks.json")),
        servers: servers(&root.join(".mcp.json")),
        enabled: Default::default(),
        name,
    }))
}

/// A file's bytes as the comparator's runtime reads them: UTF-8, an invalid sequence as U+FFFD,
/// one leading byte order mark left out (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch A:
/// a34, a35, a62).
fn decoded(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{FEFF}').unwrap_or(&text).to_owned()
}

/// The skills in `folder`: each subfolder with a `SKILL.md`, named by its front matter's name or
/// the subfolder's, described by its front matter.
fn skills(folder: &Path, plugin: &str) -> Vec<Command> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("SKILL.md").is_file())
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                entry.path(),
            )
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .filter_map(|(folder, path)| {
            let text = fs::read_to_string(path.join("SKILL.md")).ok()?;
            let text = text.replace("\r\n", "\n");
            let front = front_matter::parse(&text);
            let name = front.get("name").filter(|name| !name.is_empty());
            let name = name.map_or(folder, str::to_owned);
            let description = front.get("description").unwrap_or_default();
            Some(plugin::skill(plugin, &name, description))
        })
        .collect()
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

/// The MCP servers of an `.mcp.json` file.
fn servers(file: &Path) -> usize {
    read_json(file)
        .and_then(|config| Some(config.get("mcpServers")?.as_object()?.len()))
        .unwrap_or(0)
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
fn plugins_dir() -> Option<PathBuf> {
    Some(profile::data_dir()?.join("plugins"))
}

/// The first install record's copy, from a plugin's records in `installed_plugins.json`.
fn install_path(records: &Value) -> Option<PathBuf> {
    let path = records.as_array()?.first()?.get("installPath")?.as_str()?;
    Some(PathBuf::from(path))
}

/// A directory marketplace the user added: its folder and its manifest.
struct Market {
    location: PathBuf,
    manifest: Value,
}

impl Market {
    /// The marketplace `name` of `known_marketplaces.json`'s entries `known`, if its manifest
    /// reads.
    fn known(known: &Map<String, Value>, name: &str) -> Option<Market> {
        let location = known.get(name)?.get("installLocation")?.as_str()?;
        let location = PathBuf::from(location);
        let manifest = read_json(&location.join(MANIFEST_FOLDER).join("marketplace.json"))?;
        Some(Market { location, manifest })
    }

    /// The folder of its plugin `name`, as its manifest places it.
    fn plugin_root(&self, name: &str) -> Option<PathBuf> {
        let entry = self
            .manifest
            .get("plugins")?
            .as_array()?
            .iter()
            .find(|entry| entry.get("name").and_then(Value::as_str) == Some(name))?;
        let source = entry.get("source")?.as_str()?;
        Some(instructions::normalize(&self.location.join(source)))
    }
}

/// The entries of `known_marketplaces.json` at `file`; none when there is no file. A file that is
/// not a JSON object is refused, and stays as it is.
fn known_marketplaces(file: &Path) -> Result<Map<String, Value>, Refusal> {
    match fs::read(file) {
        Ok(bytes) => match engine::parse(&decoded(&bytes)) {
            Ok(Value::Object(known)) => Ok(known),
            Ok(_) => Err(Refusal::MarketplacesShape),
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
    /// The marketplace of this name is added.
    New(String),
    /// A marketplace of this name was already added; nothing changed.
    Again(String),
}

/// Adds the directory marketplace at `source`, relative to `workspace`: it is declared in the user
/// settings and recorded in `known_marketplaces.json`, and the profile gains an empty
/// `marketplaces` folder. An unreadable `known_marketplaces.json` refuses before anything is
/// written; a folder without a marketplace manifest after the `marketplaces` folder is made
/// (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B: b08, b16, b17).
pub fn add_marketplace(workspace: &Path, source: &str) -> Result<Added, Refusal> {
    let folder = plugins_dir().ok_or_else(no_profile)?;
    let known_file = folder.join("known_marketplaces.json");
    let mut known = known_marketplaces(&known_file)?;
    fs::create_dir_all(folder.join("marketplaces")).map_err(refusal)?;
    let location = instructions::normalize(&workspace.join(source));
    let manifest_file = location.join(MANIFEST_FOLDER).join("marketplace.json");
    let Ok(bytes) = fs::read(&manifest_file) else {
        return Err(Refusal::NoMarketplaceFile(manifest_file));
    };
    let name = engine::parse(&decoded(&bytes))
        .ok()
        .and_then(|manifest| Some(manifest.get("name")?.as_str()?.to_owned()));
    let name = name.ok_or(Refusal::MarketplaceFile(manifest_file))?;
    if known.contains_key(&name) {
        return Ok(Added::Again(name));
    }
    let path = location.display().to_string();
    let user = settings::user_settings_file().ok_or_else(no_profile)?;
    settings::add_marketplace(&name, &path).map_err(|error| settings_refusal(error, user))?;
    let entry = json!({
        "source": {"source": "directory", "path": path},
        "installLocation": path,
        "lastUpdated": process::iso_time(process::now_ms()),
    });
    known.insert(name.clone(), entry);
    write_json(&known_file, &known).map_err(refusal)?;
    Ok(Added::New(name))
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
    /// The plugin is installed. `ignored` is the scope's settings file when it is JSON but not
    /// an object: it is left as it is, and does not enable the plugin.
    New { ignored: Option<PathBuf> },
    /// It was already installed at the scope; nothing changed. `root` is the folder it loads
    /// from.
    Again { root: PathBuf },
}

/// Installs the plugin `key` (`{plugin}@{market}`) from a marketplace the user added, at `scope`
/// in `workspace`: a copy goes to `cache/{market}/{plugin}/{version}` (`plugin::cache_folder`),
/// `installed_plugins.json` records it, and the scope's settings file enables it. Every refusal
/// comes before anything is written. An `installed_plugins.json` that is not a JSON object is
/// kept as `installed_plugins.unreadable.{date}.{digest}.kept` and replaced by one with only this
/// install (evidence 2d8470be-a9e6-41ba-8299-52f8784963d2, batch B).
pub fn install(workspace: &Path, key: &str, scope: Scope) -> Result<Installed, Refusal> {
    let folder = plugins_dir().ok_or_else(no_profile)?;
    let (name, market) = key.rsplit_once('@').unwrap_or((key, ""));
    let not_found = || Refusal::NotFound {
        plugin: name.to_owned(),
        market: market.to_owned(),
    };
    let known = known_marketplaces(&folder.join("known_marketplaces.json"))?;
    let root = Market::known(&known, market)
        .and_then(|market| market.plugin_root(name))
        .filter(|root| root.is_dir())
        .ok_or_else(not_found)?;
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
    let records = installed
        .get("plugins")
        .and_then(|plugins| plugins.get(key));
    if records
        .and_then(Value::as_array)
        .is_some_and(|records| records.iter().any(same))
    {
        return Ok(Installed::Again { root });
    }
    let settings_file = settings::scope_file(scope, workspace).ok_or_else(no_profile)?;
    let enable = settings::changeable(&settings_file)
        .map_err(|error| settings_refusal(error, settings_file.clone()))?;
    let kept = match &unreadable {
        Some(bytes) => {
            let digest = credentials::sha256_hex(bytes)
                .ok_or_else(|| Refusal::Io("no SHA-256 to name the kept file".into()))?;
            Some((bytes, digest))
        }
        None => None,
    };
    let version = read_json(&root.join(MANIFEST_FOLDER).join("plugin.json"))
        .and_then(|manifest| Some(manifest.get("version")?.as_str()?.to_owned()));
    let cache_root = folder.join("cache");
    let cache = cache_root.join(plugin::cache_folder(market, name, version.as_deref()));
    if !inside(&cache, &cache_root) {
        return Err(Refusal::Io(format!(
            "{} is outside {}",
            cache.display(),
            cache_root.display()
        )));
    }
    replace_tree(&root, &cache).map_err(refusal)?;
    let now = process::iso_time(process::now_ms());
    if let Some((bytes, digest)) = kept {
        let date = now.get(..10).unwrap_or(&now);
        let name = format!("installed_plugins.unreadable.{date}.{}.kept", &digest[..12]);
        fs::write(folder.join(name), bytes).map_err(refusal)?;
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
            .entry(key.to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Some(records) = records.as_array_mut() {
            records.retain(|known| !same(known));
            records.push(record);
        }
    }
    write_json(&installed_file, &installed).map_err(refusal)?;
    if !enable {
        settings::write_back(&settings_file).map_err(refusal)?;
        return Ok(Installed::New {
            ignored: Some(settings_file),
        });
    }
    settings::enable_plugin(&settings_file, key)
        .map_err(|error| settings_refusal(error, settings_file))?;
    Ok(Installed::New { ignored: None })
}

/// `installed_plugins.json` as an install finds it.
struct InstalledFile {
    /// Its object; empty when there is no file or it is not one.
    object: Map<String, Value>,
    /// Its bytes when they are not a JSON object whose `plugins` is an object, to be kept.
    unreadable: Option<Vec<u8>>,
}

fn installed_plugins(file: &Path) -> Result<InstalledFile, Refusal> {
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
    if let Err(error) = copy_tree(from, &staging, 0) {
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

/// Copies the folder `from` and everything in it to `to`, following links, `depth` folders below
/// the plugin's own.
fn copy_tree(from: &Path, to: &Path, depth: usize) -> io::Result<()> {
    if depth > DEEPEST_COPY {
        return Err(io::Error::other(format!(
            "{} is more than {DEEPEST_COPY} folders deep",
            from.display()
        )));
    }
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let source = entry.path();
        let target = to.join(entry.file_name());
        if fs::metadata(&source)?.is_dir() {
            copy_tree(&source, &target, depth + 1)?;
        } else {
            fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
