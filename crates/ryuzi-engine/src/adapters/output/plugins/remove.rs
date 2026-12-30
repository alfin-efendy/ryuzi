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
    plugins_dir, read, read_json, refusal, skills_folder, write_json, Market, Place, Reading,
    Refusal,
};
use crate::adapters::output::{process, profile, settings};
use crate::domain::plugin::name::{self, Operand};
use crate::domain::plugin::remove::{self, Loaded, Newer, Record, Unused, Wrong};
use crate::domain::plugin::{Scope, Source};

/// The file of the install records, in the profile's `plugins` folder.
const RECORDS: &str = "installed_plugins.json";

/// What a removal reads first.
struct Installs {
    /// The profile's `plugins` folder.
    folder: PathBuf,
    /// What a newer version left in the records file; no record counts then.
    newer: Option<Newer>,
    records: Vec<Record>,
    values: Vec<(Scope, Vec<(String, bool)>)>,
    loaded: Vec<Loaded>,
}

impl Installs {
    fn read(workspace: &Path) -> Result<Installs, Refusal> {
        let data_dir = profile::data_dir().ok_or_else(no_profile)?;
        let folder = plugins_dir(&data_dir);
        let installed = installed_plugins(&folder.join(RECORDS))?.object;
        let known = known_marketplaces(&folder.join("known_marketplaces.json")).unwrap_or_default();
        let values = settings::enabled_plugins(workspace, Some(&data_dir));
        let newer = remove::newer(&installed);
        let table = installed.get("plugins").and_then(Value::as_object);
        let table = table.filter(|_| newer.is_none());
        let records: Vec<Record> = table
            .into_iter()
            .flatten()
            .filter(|(key, _)| remove::is_key(key))
            .flat_map(|(key, records)| {
                let records = records.as_array().into_iter().flatten();
                records.filter_map(|record| read_record(key, record, workspace))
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
                // As a session reads it: from the user's marketplace, else from its install's copy.
                let place = Market::known(&known, market).map(|market| market.place(plugin));
                let root = match place {
                    Some(Place::Folder(root)) => root,
                    Some(Place::Gone) => return None,
                    Some(Place::Copy) | None => install_path(key, table?.get(key)?, workspace)?,
                };
                let source = Source::Market(market.to_owned());
                let reading = Reading {
                    extensions: false,
                    workflows: false,
                };
                read(&root, source, key.to_owned(), reading).ok()?;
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
            newer,
            records,
            values,
            loaded,
        })
    }
}

/// One record of `installed_plugins.json`; a record of a scope Ryuzi does not install at is left
/// alone. On Windows a record can spell `workspace` with other slashes or the drive letter in the
/// other case: `Path` compares those as the same.
fn read_record(key: &str, record: &Value, workspace: &Path) -> Option<Record> {
    let text = |member: &str| record.get(member).and_then(Value::as_str);
    let scope = scope_of(text("scope")?)?;
    Some(Record {
        key: key.to_owned(),
        scope,
        here: scope == Scope::User || text("projectPath").map(Path::new) == Some(workspace),
        auto: record.get("auto") == Some(&Value::Bool(true)),
        version: text("version").unwrap_or("unknown").to_owned(),
    })
}

fn scope_of(name: &str) -> Option<Scope> {
    [Scope::User, Scope::Project, Scope::Local]
        .into_iter()
        .find(|scope| scope.name() == name)
}

/// Why nothing was removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    Wrong(Wrong),
    /// The scope's settings `file` still turns the plugin `key` on or, when `on` is false, does not
    /// read; `detail` is why it could not be changed. The plugin stays installed.
    SettingsStillOn {
        key: String,
        file: PathBuf,
        on: bool,
        detail: Option<String>,
    },
    /// A newer version wrote the records `file`.
    Newer {
        file: PathBuf,
        newer: Newer,
    },
    /// The records `file` could not be written; `denied` when the system does not permit it.
    Records {
        file: PathBuf,
        detail: String,
        denied: bool,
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
    /// The data folder stays, as asked or because another plugin uses it.
    pub kept_data: bool,
    /// The saved options could not be deleted from the user settings.
    pub options_left: bool,
}

/// Uninstalls the plugin `operand` names at `scope` in `workspace`. The scope's `enabledPlugins`
/// entry goes first, and nothing more changes while that file still turns the plugin on; then the
/// record goes, and then what `clean_up` removes.
pub fn uninstall(
    workspace: &Path,
    operand: &str,
    scope: Scope,
    keep_data: bool,
) -> Result<Uninstalled, Failed> {
    if let Operand::Unbacked(kind) = name::operand(operand) {
        let skills = skills_folder().unwrap_or_default();
        return Err(Refusal::Unbacked { kind, skills }.into());
    }
    let installs = Installs::read(workspace)?;
    if let Some(newer) = installs.newer {
        let file = installs.folder.join(RECORDS);
        return Err(Failed::Newer { file, newer });
    }
    let key = remove::target(
        operand,
        scope,
        &installs.records,
        &installs.values,
        &installs.loaded,
    )
    .map_err(Failed::Wrong)?;
    let dependents = remove::dependents(&key, &installs.values, &installs.loaded);
    let installed: Vec<&str> = installs.records.iter().map(|r| r.key.as_str()).collect();
    switch_off(workspace, &key, scope, &installed)?;
    let removed = take_records(&installs.folder, workspace, &[&key], scope)?;
    Ok(Uninstalled {
        kept_data: keep_data || remove::shares_data(removed.keys(), &key),
        options_left: clean_up(&installs.folder, &removed, keep_data),
        key,
        dependents,
    })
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

/// Removes the installs of `keys` at `scope` in `workspace`: the records first, then the
/// `enabledPlugins` entries, then what `clean_up` removes. A settings file that cannot be changed
/// keeps its entries, and the comparator does not say so
/// (fixtures/extensions/plugin-prune-print.json, case `review/p-read-only`).
pub fn prune(workspace: &Path, keys: &[&str], scope: Scope, keep_data: bool) -> Result<(), Failed> {
    let folder = plugins_dir(&profile::data_dir().ok_or_else(no_profile)?);
    let removed = take_records(&folder, workspace, keys, scope)?;
    if let Some(file) = settings::scope_file(scope, workspace) {
        let installed: Vec<&str> = removed.keys().collect();
        let _ = settings::change_member(&file, "enabledPlugins", |enabled| {
            let mut found = false;
            for key in keys {
                found |= drop_spelled(enabled, key, &installed);
            }
            found
        });
    }
    clean_up(&folder, &removed, keep_data);
    Ok(())
}

/// Takes the plugin `key` out of the settings file of `scope`, then reads the file again: what
/// counts is whether it still turns the plugin on, not whether the change failed.
fn switch_off(workspace: &Path, key: &str, scope: Scope, installed: &[&str]) -> Result<(), Failed> {
    let file = settings::scope_file(scope, workspace).ok_or_else(no_profile)?;
    let changed = settings::change_member(&file, "enabledPlugins", |enabled| {
        drop_spelled(enabled, key, installed)
    });
    let on = match settings::member(&file, "enabledPlugins") {
        Ok(enabled) => {
            let left = remove::spelled(enabled.keys().map(String::as_str), key);
            match left.map(|left| &enabled[left]) {
                None | Some(Value::Null | Value::Bool(false)) => return Ok(()),
                Some(_) => true,
            }
        }
        Err(_) => false,
    };
    let detail = changed.err().map(|error| match error.kind() {
        io::ErrorKind::InvalidData => {
            format!("Invalid JSON syntax in settings file at {}", file.display())
        }
        _ => error.to_string(),
    });
    Err(Failed::SettingsStillOn {
        key: key.to_owned(),
        file,
        on,
        detail,
    })
}

/// The install records after a removal.
struct Removed {
    /// The `plugins` object of `installed_plugins.json`.
    table: Map<String, Value>,
    /// Each plugin with no install left anywhere, and the cache copies its records named.
    gone: Vec<(String, Vec<PathBuf>)>,
}

impl Removed {
    /// The plugins that still have records.
    fn keys(&self) -> impl Iterator<Item = &str> {
        self.table.keys().map(String::as_str)
    }
}

/// Takes the records of `keys` at `scope` in `workspace` out of the records file. Of two records
/// that spell the Workspace in two ways, only the one that spells it as this launch does goes.
fn take_records(
    folder: &Path,
    workspace: &Path,
    keys: &[&str],
    scope: Scope,
) -> Result<Removed, Failed> {
    let file = folder.join(RECORDS);
    let mut installed = installed_plugins(&file)?.object;
    let mut table = match installed.get("plugins") {
        Some(Value::Object(table)) => table.clone(),
        _ => Map::new(),
    };
    let project = workspace.display().to_string();
    let mut gone = Vec::new();
    for &key in keys {
        let Some(records) = table.get_mut(key).and_then(Value::as_array_mut) else {
            continue;
        };
        let here = |record: &Value| {
            read_record(key, record, workspace)
                .is_some_and(|record| record.scope == scope && record.here)
        };
        let exact = |record: &Value| {
            let path = record.get("projectPath").and_then(Value::as_str);
            here(record) && path.is_none_or(|path| path == project)
        };
        let any_exact = records.iter().any(exact);
        let mut copies = Vec::new();
        records.retain(|record| {
            let found = match any_exact {
                true => exact(record),
                false => here(record),
            };
            if found {
                let copy = record.get("installPath").and_then(Value::as_str);
                copies.extend(copy.map(PathBuf::from));
            }
            !found
        });
        if records.is_empty() {
            drop_entry(&mut table, key);
            gone.push((key.to_owned(), copies));
        }
    }
    installed.insert("version".into(), Value::from(2));
    installed.insert("plugins".into(), Value::Object(table.clone()));
    match write_json(&file, &installed) {
        Ok(()) => Ok(Removed { table, gone }),
        Err(error) => Err(Failed::Records {
            file,
            detail: error.to_string(),
            denied: error.kind() == io::ErrorKind::PermissionDenied,
        }),
    }
}

/// Removes what the plugins that are gone leave behind: each cache copy gets the `.orphaned_at`
/// mark, the saved options go, and the data folder goes unless `keep_data` or another plugin uses
/// it. The removal is done by now, so a step that fails stops no other one. The comparator reports
/// none but the options (cases `review/u-data-in-use` and `review/u-read-only-options`): this says
/// whether some are left.
fn clean_up(folder: &Path, removed: &Removed, keep_data: bool) -> bool {
    let mut options_left = false;
    for (key, copies) in &removed.gone {
        for copy in copies {
            mark_unused(folder, &removed.table, copy);
        }
        if let Some(user) = settings::user_settings_file() {
            let deleted =
                settings::change_member(&user, "pluginConfigs", |saved| drop_entry(saved, key));
            options_left |= deleted.is_err();
        }
        let data = remove::data_folder(key);
        let shared = remove::shares_data(removed.keys(), key);
        if !keep_data && !shared && name::is_plain_folder(&data) {
            let _ = fs::remove_dir_all(folder.join("data").join(data));
        }
    }
    options_left
}

/// Marks the cache copy `copy` with the time, unless a record of `table`, the records' `plugins`
/// object, names it.
pub(super) fn mark_unused(folder: &Path, table: &Map<String, Value>, copy: &Path) {
    let records = table.values().filter_map(Value::as_array).flatten();
    let mut paths = records.filter_map(|record| record.get("installPath")?.as_str());
    let used = paths.any(|path| Path::new(path) == copy);
    // Through a link the mark would land in a folder that is not the cache's.
    let plain = fs::symlink_metadata(copy).is_ok_and(|found| found.is_dir());
    if plain && inside(copy, &folder.join("cache")) && !used {
        let _ = fs::write(copy.join(".orphaned_at"), process::now_ms().to_string());
    }
}

/// Uninstalls every plugin whose key ends with `ending`, `@` and a marketplace's name, at every
/// scope and in every Workspace, as removing the marketplace does. The keys, in the file's order.
pub(super) fn uninstall_market(folder: &Path, ending: &str) -> Result<Vec<String>, Refusal> {
    let file = folder.join(RECORDS);
    let mut installed = installed_plugins(&file)?.object;
    if remove::newer(&installed).is_some() {
        return Ok(Vec::new());
    }
    let Some(Value::Object(table)) = installed.get("plugins") else {
        return Ok(Vec::new());
    };
    let mut table = table.clone();
    let keys = table.keys().filter(|key| key.ends_with(ending)).cloned();
    let keys: Vec<String> = keys.collect();
    if keys.is_empty() {
        return Ok(keys);
    }
    let mut gone = Vec::new();
    for key in &keys {
        let records = table.get(key).and_then(Value::as_array);
        let copies = records
            .into_iter()
            .flatten()
            .filter_map(|record| record.get("installPath")?.as_str())
            .map(PathBuf::from)
            .collect();
        drop_entry(&mut table, key);
        gone.push((key.clone(), copies));
    }
    installed.insert("version".into(), Value::from(2));
    installed.insert("plugins".into(), Value::Object(table.clone()));
    write_json(&file, &installed).map_err(refusal)?;
    clean_up(folder, &Removed { table, gone }, false);
    Ok(keys)
}

/// Takes the entry for the plugin `key` out of `enabled`, also when only its case differs and no
/// other plugin in `installed` has that key; says whether there was one.
fn drop_spelled(enabled: &mut Map<String, Value>, key: &str, installed: &[&str]) -> bool {
    let names = enabled.keys().map(String::as_str);
    let names = names.filter(|name| *name == key || !installed.contains(name));
    match remove::spelled(names, key).map(str::to_owned) {
        Some(name) => drop_entry(enabled, &name),
        None => false,
    }
}

/// Takes `key` out of `entries`, keeping the others in their order; says whether it was there.
fn drop_entry(entries: &mut Map<String, Value>, key: &str) -> bool {
    let found = entries.contains_key(key);
    entries.retain(|name, _| name != key);
    found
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
