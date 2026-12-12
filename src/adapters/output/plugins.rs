//! Plugins on disk (ADR 0046): reading a plugin folder's manifest, commands, skills, agents, hook
//! handlers and MCP servers without running any of them; the profile's `plugins/` folder, which
//! holds the marketplaces the user added (`known_marketplaces.json`), the installed plugins
//! (`installed_plugins.json` and copies in `cache/`) and each loaded plugin's `data/` folder; and
//! adding a directory marketplace and installing from it, as the comparator's CLI forms do
//! (fixtures/extensions/plugin-dir-print.json, enabled-plugins-and-disable-all-hooks-print.json,
//! plugin-marketplace-install-remove-120x40.json). Nothing is fetched: a directory marketplace is
//! read where it lies.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::{agents, commands, front_matter, instructions, process, profile, settings};
use crate::domain::command::Origin;
use crate::domain::plugin::{self, Failure, Inventory, Plugin, Scope, Source};

/// The manifest folder of a plugin or a marketplace (ADR 0046).
const MANIFEST_FOLDER: &str = ".ryuzi-plugin";

/// The plugins a launch in `workspace` loads: those of the `--plugin-dir` options `dirs`, unless
/// an `enabledPlugins` value turns one off, then the installed ones an `enabledPlugins` value
/// turns on, each read from its marketplace's folder. Each loaded plugin's data folder is made.
pub fn load(workspace: &Path, dirs: &[String]) -> Inventory {
    let enabled = settings::enabled_plugins(workspace);
    let mut inventory = Inventory::default();
    for (index, dir) in dirs.iter().enumerate() {
        let root = instructions::normalize(&workspace.join(dir));
        match read(&root, Source::Inline, format!("inline[{index}]")) {
            Some(Ok(mut plugin)) => match plugin::deciding(&enabled, &plugin.key()) {
                Some((_, false)) => {}
                deciding => {
                    plugin.enabled_by = deciding.map(|(scope, _)| scope);
                    inventory.plugins.push(plugin);
                }
            },
            Some(Err(failure)) => inventory.failures.push(failure),
            None => {}
        }
    }
    for key in installed_keys() {
        let Some((scope, true)) = plugin::deciding(&enabled, &key) else {
            continue;
        };
        let Some((name, market)) = key.rsplit_once('@') else {
            continue;
        };
        let Some(root) = market_root(market, name).or_else(|| install_path(&key)) else {
            continue;
        };
        match read(&root, Source::Market(market.to_owned()), key.clone()) {
            Some(Ok(mut plugin)) => {
                plugin.enabled_by = Some(scope);
                inventory.plugins.push(plugin);
            }
            Some(Err(failure)) => inventory.failures.push(failure),
            None => {}
        }
    }
    if let Some(data) = plugins_dir().map(|dir| dir.join("data")) {
        for plugin in &inventory.plugins {
            let _ = fs::create_dir_all(data.join(plugin.data_folder()));
        }
    }
    inventory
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
    let manifest = match fs::read_to_string(&manifest_file) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(manifest) => manifest,
            Err(error) => {
                let at = offset(&text, error.line(), error.column());
                let eof = error.classify() == serde_json::error::Category::Eof;
                let detail = plugin::parse_error_detail(&text, at, eof);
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
        enabled_by: None,
        name,
    }))
}

/// The byte offset of `line` and `column`, both counted from one, in `text`.
fn offset(text: &str, line: usize, column: usize) -> usize {
    let start: usize = text
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum();
    (start + column.saturating_sub(1)).min(text.len())
}

/// The skills in `folder`: each subfolder with a `SKILL.md`, named by its front matter's name or
/// the subfolder's, described by its front matter.
fn skills(folder: &Path, plugin: &str) -> Vec<crate::domain::command::Command> {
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
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

/// The profile's `plugins` folder.
fn plugins_dir() -> Option<PathBuf> {
    Some(profile::data_dir()?.join("plugins"))
}

/// The keys of `installed_plugins.json`, in the file's order.
fn installed_keys() -> Vec<String> {
    plugins_dir()
        .and_then(|dir| read_json(&dir.join("installed_plugins.json")))
        .and_then(|installed| {
            Some(
                installed
                    .get("plugins")?
                    .as_object()?
                    .keys()
                    .cloned()
                    .collect(),
            )
        })
        .unwrap_or_default()
}

/// The first install record's copy of the plugin `key`.
fn install_path(key: &str) -> Option<PathBuf> {
    let installed = read_json(&plugins_dir()?.join("installed_plugins.json"))?;
    let records = installed.get("plugins")?.get(key)?.as_array()?;
    Some(PathBuf::from(
        records.first()?.get("installPath")?.as_str()?,
    ))
}

/// The folder of the plugin `name` in the marketplace `market` the user added, as its manifest
/// places it.
fn market_root(market: &str, name: &str) -> Option<PathBuf> {
    let known = read_json(&plugins_dir()?.join("known_marketplaces.json"))?;
    let location = PathBuf::from(known.get(market)?.get("installLocation")?.as_str()?);
    let manifest = read_json(&location.join(MANIFEST_FOLDER).join("marketplace.json"))?;
    let entry = manifest
        .get("plugins")?
        .as_array()?
        .iter()
        .find(|entry| entry.get("name").and_then(Value::as_str) == Some(name))?;
    let source = entry.get("source")?.as_str()?;
    Some(instructions::normalize(&location.join(source)))
}

/// Adds the directory marketplace at `source`, relative to `workspace`: it is declared in the user
/// settings and recorded in `known_marketplaces.json`, and the profile gains an empty
/// `marketplaces` folder. Returns the marketplace's name; `None` when `source` is not a folder
/// with a marketplace manifest, or a file could not be written.
pub fn add_marketplace(workspace: &Path, source: &str) -> Option<String> {
    let location = instructions::normalize(&workspace.join(source));
    let manifest = read_json(&location.join(MANIFEST_FOLDER).join("marketplace.json"))?;
    let name = manifest.get("name")?.as_str()?.to_owned();
    let path = location.display().to_string();
    settings::add_marketplace(&name, &path).ok()?;
    let dir = plugins_dir()?;
    fs::create_dir_all(dir.join("marketplaces")).ok()?;
    let entry = json!({
        "source": {"source": "directory", "path": path},
        "installLocation": path,
        "lastUpdated": process::iso_time(process::now_ms()),
    });
    update(&dir.join("known_marketplaces.json"), |known| {
        known.insert(name.clone(), entry);
    })
    .ok()?;
    Some(name)
}

/// Installs the plugin `key` (`{plugin}@{market}`) from a marketplace the user added, at `scope`
/// in `workspace`: a copy goes to `cache/{market}/{plugin}/{version}`, `installed_plugins.json`
/// records it, and the scope's settings file enables it. `None` when the marketplace, the plugin
/// or its version is not found, or a file could not be written.
pub fn install(workspace: &Path, key: &str, scope: Scope) -> Option<()> {
    let (name, market) = key.rsplit_once('@')?;
    let root = market_root(market, name)?;
    let manifest = read_json(&root.join(MANIFEST_FOLDER).join("plugin.json"))?;
    let version = manifest.get("version")?.as_str()?.to_owned();
    let dir = plugins_dir()?;
    let cache = dir.join("cache").join(market).join(name).join(&version);
    copy_tree(&root, &cache).ok()?;
    let now = process::iso_time(process::now_ms());
    let mut record = json!({
        "scope": scope.name(),
        "installPath": cache.display().to_string(),
        "version": version,
        "installedAt": now,
        "lastUpdated": now,
    });
    let project = workspace.display().to_string();
    if scope != Scope::User {
        record["projectPath"] = Value::from(project.as_str());
    }
    update(&dir.join("installed_plugins.json"), |installed| {
        installed.insert("version".into(), Value::from(2));
        let plugins = installed
            .entry("plugins")
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(plugins) = plugins.as_object_mut() else {
            return;
        };
        let records = plugins
            .entry(key.to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        if let Some(records) = records.as_array_mut() {
            let same = |known: &Value| {
                known.get("scope") == record.get("scope")
                    && known.get("projectPath") == record.get("projectPath")
            };
            records.retain(|known| !same(known));
            records.push(record);
        }
    })
    .ok()?;
    let file = settings::scope_file(scope, workspace)?;
    settings::enable_plugin(&file, key).ok()
}

/// Applies `edit` to the JSON object in `file`, or to an empty one, and writes it with two-space
/// indents.
fn update(file: &Path, edit: impl FnOnce(&mut Map<String, Value>)) -> io::Result<()> {
    let mut object = match read_json(file) {
        Some(Value::Object(object)) => object,
        _ => Map::new(),
    };
    edit(&mut object);
    fs::write(file, serde_json::to_string_pretty(&object)?)
}

/// Copies the folder `from` and everything in it to `to`.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offsets_count_lines_and_columns_from_one() {
        let text = "{\n  \"a\": 1,\n";
        assert_eq!(offset(text, 1, 1), 0);
        assert_eq!(offset(text, 2, 3), 4);
        assert_eq!(offset(text, 3, 0), text.len());
    }
}
