//! The disk side of `plugin uninstall`, `prune` and `restore-set-aside`: the install records, the
//! settings files and the profile's plugin folders (`domain::plugin::remove` holds the rules). An
//! uninstalled copy stays in the cache under a `.orphaned_at` mark that holds the time, as the
//! comparator leaves it (fixtures/extensions/plugin-uninstall-print.json).

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::{
    inside, install_path, installed_plugins, known_marketplaces, manifest_path, no_profile,
    plugins_dir, read, read_json, refusal, write_json, Market, Refusal,
};
use crate::adapters::output::{process, profile, settings};
use crate::domain::plugin::name;
use crate::domain::plugin::remove::{self, Loaded, Record, Unused, Wrong};
use crate::domain::plugin::{Scope, Source};

/// What a removal reads first.
struct Installs {
    /// The profile's `plugins` folder.
    folder: PathBuf,
    /// The object of `installed_plugins.json`; empty when it does not read.
    installed: Map<String, Value>,
    records: Vec<Record>,
    values: Vec<(Scope, Vec<(String, bool)>)>,
    loaded: Vec<Loaded>,
}

impl Installs {
    fn read(workspace: &Path) -> Result<Installs, Refusal> {
        let data_dir = profile::data_dir().ok_or_else(no_profile)?;
        let folder = plugins_dir(&data_dir);
        let installed = installed_plugins(&folder.join("installed_plugins.json"))?.object;
        let known = known_marketplaces(&folder.join("known_marketplaces.json")).unwrap_or_default();
        let values = settings::enabled_plugins(workspace, Some(&data_dir));
        let table = installed.get("plugins").and_then(Value::as_object);
        let project = workspace.display().to_string();
        let records: Vec<Record> = table
            .into_iter()
            .flatten()
            .flat_map(|(key, records)| {
                let records = records.as_array().into_iter().flatten();
                records.filter_map(|record| read_record(key, record, &project))
            })
            .collect();
        let named = values
            .iter()
            .flat_map(|(_, entries)| entries.iter().map(|(key, _)| key.as_str()))
            .collect::<HashSet<_>>();
        let mut seen = HashSet::new();
        let loaded = records
            .iter()
            .map(|record| record.key.as_str())
            .chain(
                values
                    .iter()
                    .flat_map(|(_, entries)| entries.iter().map(|(key, _)| key.as_str())),
            )
            .filter(|key| named.contains(key) && seen.insert(*key))
            .filter_map(|key| {
                let (plugin, market) = key.rsplit_once('@')?;
                // A plugin is read from its marketplace; without one, from its install's copy.
                let root = match Market::known(&known, market) {
                    Some(market) => market.plugin_root(plugin)?,
                    None => install_path(table?.get(key)?)?,
                };
                let source = Source::Market(market.to_owned());
                read(&root, source, key.to_owned(), false).ok()?;
                let manifest = read_json(&manifest_path(&root, "plugin.json")).unwrap_or_default();
                Some(Loaded {
                    key: key.to_owned(),
                    dependencies: remove::dependencies(&manifest, "dependencies", market),
                    optional: remove::dependencies(&manifest, "optionalDependencies", market),
                })
            })
            .collect();
        Ok(Installs {
            folder,
            installed,
            records,
            values,
            loaded,
        })
    }
}

/// One record of `installed_plugins.json`; a record of a scope Ryuzi does not install at is left
/// alone.
fn read_record(key: &str, record: &Value, project: &str) -> Option<Record> {
    let text = |member: &str| record.get(member).and_then(Value::as_str);
    let scope = scope_of(text("scope")?)?;
    Some(Record {
        key: key.to_owned(),
        scope,
        here: scope == Scope::User || text("projectPath") == Some(project),
        auto: record.get("auto") == Some(&Value::Bool(true)),
        version: text("version").unwrap_or("unknown").to_owned(),
    })
}

fn scope_of(name: &str) -> Option<Scope> {
    [Scope::User, Scope::Project, Scope::Local]
        .into_iter()
        .find(|scope| scope.name() == name)
}

/// Why nothing, or not everything, was removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    Wrong(Wrong),
    /// The settings file of the scope could not be changed, so the plugin `key` stays installed.
    SettingsStillOn {
        key: String,
        file: PathBuf,
        detail: String,
    },
    Other(Refusal),
}

impl From<Refusal> for Failed {
    fn from(refusal: Refusal) -> Failed {
        Failed::Other(refusal)
    }
}

/// What `uninstall` removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uninstalled {
    pub key: String,
    /// The names of the plugins that are on and depend on it.
    pub dependents: Vec<String>,
}

/// Uninstalls the plugin `operand` names at `scope` in `workspace` (`remove_key`).
pub fn uninstall(
    workspace: &Path,
    operand: &str,
    scope: Scope,
    keep_data: bool,
) -> Result<Uninstalled, Failed> {
    let installs = Installs::read(workspace)?;
    let key = remove::target(
        operand,
        scope,
        &installs.records,
        &installs.values,
        &installs.loaded,
    )
    .map_err(Failed::Wrong)?;
    let dependents = remove::dependents(&key, &installs.values, &installs.loaded);
    remove_key(workspace, &key, scope, keep_data)?;
    Ok(Uninstalled { key, dependents })
}

/// What `plugin prune` finds at `scope` in `workspace`.
pub fn unused(workspace: &Path, scope: Scope) -> Result<Unused, Refusal> {
    let installs = Installs::read(workspace)?;
    Ok(remove::unused(
        scope,
        &installs.records,
        &installs.values,
        &installs.loaded,
    ))
}

/// Removes the install of `key` at `scope` in `workspace`: the scope's `enabledPlugins` entry and
/// the record, and the `.orphaned_at` mark goes into a cache copy no record uses any more. With no
/// install left anywhere, the options saved in the user settings go too, and the data folder unless
/// `keep_data`.
pub fn remove_key(
    workspace: &Path,
    key: &str,
    scope: Scope,
    keep_data: bool,
) -> Result<(), Failed> {
    let Installs {
        folder,
        mut installed,
        ..
    } = Installs::read(workspace)?;
    let file = settings::scope_file(scope, workspace).ok_or_else(no_profile)?;
    settings::change_member(&file, "enabledPlugins", |enabled| drop_entry(enabled, key)).map_err(
        |error| Failed::SettingsStillOn {
            key: key.to_owned(),
            detail: match error.kind() {
                io::ErrorKind::InvalidData => {
                    format!("Invalid JSON syntax in settings file at {}", file.display())
                }
                _ => error.to_string(),
            },
            file: file.clone(),
        },
    )?;

    let project = workspace.display().to_string();
    let mut removed = Vec::new();
    let mut left = false;
    if let Some(table) = installed.get_mut("plugins").and_then(Value::as_object_mut) {
        if let Some(records) = table.get_mut(key).and_then(Value::as_array_mut) {
            records.retain(|record| {
                let found = read_record(key, record, &project)
                    .is_some_and(|record| record.scope == scope && record.here);
                if found {
                    removed.extend(record.get("installPath").cloned());
                }
                !found
            });
            left = !records.is_empty();
        }
        if !left {
            drop_entry(table, key);
        }
    }
    installed.insert("version".into(), Value::from(2));
    write_json(&folder.join("installed_plugins.json"), &installed).map_err(refusal)?;

    if !left {
        // A user settings file that does not read keeps the options; the plugin is gone anyway.
        if let Some(user) = settings::user_settings_file() {
            let _ = settings::change_member(&user, "pluginConfigs", |saved| drop_entry(saved, key));
        }
        if !keep_data {
            delete_data(&folder, key).map_err(refusal)?;
        }
    }
    let table = installed.get("plugins").and_then(Value::as_object);
    for path in removed {
        let used = table
            .into_iter()
            .flat_map(Map::values)
            .filter_map(Value::as_array)
            .flatten()
            .any(|record| record.get("installPath") == Some(&path));
        let Some(copy) = path.as_str().map(Path::new) else {
            continue;
        };
        if !used && inside(copy, &folder.join("cache")) && copy.is_dir() {
            fs::write(copy.join(".orphaned_at"), process::now_ms().to_string()).map_err(refusal)?;
        }
    }
    Ok(())
}

/// Takes `key` out of `entries`, keeping the others in their order; says whether it was there.
fn drop_entry(entries: &mut Map<String, Value>, key: &str) -> bool {
    let found = entries.contains_key(key);
    entries.retain(|name, _| name != key);
    found
}

/// Deletes the data folder of the plugin `key`, `plugins/data/{name}-{market}`, if it has one.
fn delete_data(folder: &Path, key: &str) -> io::Result<()> {
    let Some((plugin, market)) = key.rsplit_once('@') else {
        return Ok(());
    };
    let data = format!("{plugin}-{market}");
    if !name::is_plain_folder(&data) {
        return Ok(());
    }
    match fs::remove_dir_all(folder.join("data").join(data)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Gives back, or deletes with `discard`, the options set aside for `plugin` in the user settings;
/// says how many entries there were. An error means the file could not be changed.
pub fn restore_set_aside(plugin: &str, discard: bool) -> io::Result<usize> {
    let file =
        settings::user_settings_file().ok_or_else(|| io::Error::other("no profile folder"))?;
    let mut held = 0;
    settings::change_member(&file, "pluginConfigs", |configs| {
        held = remove::restore(configs, plugin, discard);
        held > 0
    })?;
    Ok(held)
}
