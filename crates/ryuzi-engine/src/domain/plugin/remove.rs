//! Which installed plugin `plugin uninstall` removes, which auto-installed ones nothing needs, and
//! what `plugin restore-set-aside` gives back (fixtures/extensions/plugin-uninstall-print.json,
//! plugin-prune-print.json and plugin-restore-set-aside-print.json). A plugin's key is
//! `{name}@{market}`.

use std::collections::HashSet;

use serde_json::{Map, Value};

use super::name::{is_id_part, operand, Operand};
use super::{deciding, EnabledPlugins, Scope};

/// An install record, as far as a removal reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub key: String,
    pub scope: Scope,
    /// Whether it counts in this Workspace; a user record counts in every one.
    pub here: bool,
    /// Installed as another plugin's dependency.
    pub auto: bool,
    pub version: String,
}

/// A plugin that an `enabledPlugins` value names, on or off, and that loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub key: String,
    /// The keys its manifest depends on, and those it can do without.
    pub dependencies: Vec<String>,
    pub optional: Vec<String>,
}

/// The name part of a plugin's key.
pub fn name(key: &str) -> &str {
    key.rsplit_once('@').map_or(key, |(name, _)| name)
}

/// The keys the list `field` of a manifest names. A dependency is `name`, `name@market` (either
/// with a `@^` version after it) or an object with `name` and `marketplace`; one without a
/// marketplace is in `market`, the marketplace of the plugin that has it.
pub fn dependencies(manifest: &Value, field: &str, market: &str) -> Vec<String> {
    let entries = manifest.get(field).and_then(Value::as_array);
    entries
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let (name, of) = match entry {
                Value::String(text) => {
                    let mut parts = text.split('@');
                    let name = parts.next()?;
                    (name, parts.next().filter(|part| !part.starts_with('^')))
                }
                _ => (
                    entry.get("name")?.as_str()?,
                    entry.get("marketplace").and_then(Value::as_str),
                ),
            };
            (!name.is_empty()).then(|| format!("{name}@{}", of.unwrap_or(market)))
        })
        .collect()
}

/// What a newer version left in `installed_plugins.json` that this one does not know. A removal
/// changes nothing then, so that nothing of it is lost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Newer {
    /// The file's format has this version.
    Format(String),
    /// These keys hold something other than install records.
    Records(Vec<String>),
}

/// The newer version's part of `installed`, the object of `installed_plugins.json`. A key that is
/// no plugin's is not looked at.
pub fn newer(installed: &Map<String, Value>) -> Option<Newer> {
    let version = installed
        .get("version")
        .filter(|version| version.is_number());
    if let Some(version) = version.filter(|version| version.as_f64() > Some(2.0)) {
        return Some(Newer::Format(version.to_string()));
    }
    let table = installed.get("plugins")?.as_object()?;
    let known = |records: &Value| {
        records
            .as_array()
            .is_some_and(|records| records.iter().all(is_record))
    };
    let unknown: Vec<String> = table
        .iter()
        .filter(|(key, records)| is_key(key) && !known(records))
        .map(|(key, _)| key.clone())
        .collect();
    (!unknown.is_empty()).then_some(Newer::Records(unknown))
}

fn is_record(record: &Value) -> bool {
    let scope = record.get("scope").and_then(Value::as_str);
    let text = |member: &str| record.get(member).is_none_or(Value::is_string);
    matches!(scope, Some("managed" | "user" | "project" | "local"))
        && record.get("installPath").is_some_and(Value::is_string)
        && text("projectPath")
        && text("version")
        && record.get("auto").is_none_or(Value::is_boolean)
}

/// Whether `key` is a plugin's key, `{name}@{market}`.
pub fn is_key(key: &str) -> bool {
    key.split_once('@')
        .is_some_and(|(name, market)| is_id_part(name) && is_id_part(market))
}

/// The one of `keys` that is `key`, else the first that is `key` in another case.
pub fn spelled<'a>(keys: impl Iterator<Item = &'a str> + Clone, key: &str) -> Option<&'a str> {
    let mut exact = keys.clone();
    let mut folded = keys;
    exact
        .find(|found| *found == key)
        .or_else(|| folded.find(|found| same(found, key)))
}

fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// Whether one of the plugins `others` keeps its data in the folder of `key`: two keys can make
/// one folder, as `p@a-m` and `p-a@m` do.
pub fn shares_data<'a>(mut others: impl Iterator<Item = &'a str>, key: &str) -> bool {
    let folder = data_folder(key);
    others.any(|other| other != key && same(&data_folder(other), &folder))
}

/// The name of the data folder of the plugin `key`, `{name}-{market}`.
pub fn data_folder(key: &str) -> String {
    key.replace('@', "-")
}

/// Why `plugin uninstall` removes nothing at the scope asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    NotFound,
    /// Known, but with no install at the scope and none to name at another.
    NotAtScope,
    /// Installed at this other scope.
    OtherScope(Scope),
    /// Installed for the project, and the project's settings file turns it on.
    EnabledAtProject,
}

/// The key `wanted` (`name@market`, or a bare name, in any case) names for an uninstall at
/// `scope`.
pub fn target(
    wanted: &str,
    scope: Scope,
    records: &[Record],
    values: &EnabledPlugins,
    loaded: &[Loaded],
) -> Result<String, Wrong> {
    let installed = |key: &str| {
        records
            .iter()
            .any(|record| record.key == key && record.scope == scope && record.here)
    };
    let wanted_name = match operand(wanted) {
        Operand::Plugin { name, .. } => name,
        Operand::Unbacked(_) => name(wanted).to_owned(),
    };
    let loads = loaded
        .iter()
        .any(|plugin| same(name(&plugin.key), &wanted_name));
    let key = if wanted.contains('@') {
        let keys = records.iter().map(|record| record.key.as_str());
        match spelled(keys, wanted) {
            Some(key) => key.to_owned(),
            // The plugin that loads can be another marketplace's.
            None if loads => wanted.to_owned(),
            None => return Err(Wrong::NotFound),
        }
    } else {
        // The keys with that name, the exact spelling first.
        let matching = |keys: Vec<&str>| -> Vec<String> {
            let mut keys: Vec<String> = keys
                .into_iter()
                .filter(|key| same(name(key), wanted))
                .map(str::to_owned)
                .collect();
            keys.sort_by_key(|key| name(key) != wanted);
            keys
        };
        let keys = if loads {
            // A plugin that loads is looked for under the names the scope's own settings give it.
            let entries = values.iter().filter(|(file, _)| *file == scope);
            let entries = entries.flat_map(|(_, entries)| entries.iter());
            let mut keys = matching(entries.map(|(key, _)| key.as_str()).collect());
            keys.push(wanted.to_owned());
            keys
        } else {
            matching(records.iter().map(|record| record.key.as_str()).collect())
        };
        let at_scope = keys.iter().find(|key| installed(key));
        at_scope.or(keys.first()).cloned().ok_or(Wrong::NotFound)?
    };
    if installed(&key) {
        return Ok(key);
    }
    // The scope to name: one that counts here, else the first record's.
    let installs = || records.iter().filter(|record| record.key == key);
    let other = [Scope::Local, Scope::Project, Scope::User]
        .into_iter()
        .find(|&other| installs().any(|record| record.scope == other && record.here))
        .or_else(|| installs().next().map(|record| record.scope));
    Err(match other {
        Some(other) if other == scope => Wrong::NotAtScope,
        Some(Scope::Project) if on(values, Scope::Project).any(|on| on == key) => {
            Wrong::EnabledAtProject
        }
        Some(other) => Wrong::OtherScope(other),
        None => Wrong::NotAtScope,
    })
}

/// The keys the settings file of `scope` turns on.
fn on(values: &EnabledPlugins, scope: Scope) -> impl Iterator<Item = &str> {
    values
        .iter()
        .filter(move |(file, _)| *file == scope)
        .flat_map(|(_, entries)| entries.iter())
        .filter(|(_, on)| *on)
        .map(|(key, _)| key.as_str())
}

/// The auto-installed plugins of a scope that nothing needs, or why there are none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unused {
    /// The scope has no auto-installed plugin.
    NoneAuto,
    /// These installed plugins do not load, so what they need is not known.
    Unloadable(Vec<String>),
    /// Each of this many auto-installed plugins is needed.
    AllNeeded(usize),
    /// The unused ones: each one's key and version.
    Orphans(Vec<(String, String)>),
}

/// What is unused at `scope`. A plugin is needed when a plugin installed by hand at the scope, or
/// one the scope's settings turn on, depends on it, directly or through another; a local scope
/// counts the project's installs and settings too.
pub fn unused(
    scope: Scope,
    records: &[Record],
    values: &EnabledPlugins,
    loaded: &[Loaded],
) -> Unused {
    let at: Vec<&Record> = records
        .iter()
        .filter(|record| record.scope == scope && record.here)
        .collect();
    let (auto, manual): (Vec<&Record>, Vec<&Record>) =
        at.iter().copied().partition(|record| record.auto);
    if auto.is_empty() {
        return Unused::NoneAuto;
    }
    let plugin = |key: &str| loaded.iter().find(|plugin| plugin.key == key);
    let unloadable: Vec<String> = manual
        .iter()
        .chain(&auto)
        .filter(|record| plugin(&record.key).is_none())
        .map(|record| record.key.clone())
        .collect();
    if !unloadable.is_empty() {
        return Unused::Unloadable(unloadable);
    }
    let shared: &[Scope] = match scope {
        Scope::Local => &[Scope::Local, Scope::Project],
        Scope::Project => &[Scope::Project],
        Scope::User => &[Scope::User],
    };
    let mut wanted: Vec<&str> = manual.iter().map(|record| record.key.as_str()).collect();
    wanted.extend(
        shared
            .iter()
            .flat_map(|&file| on(values, file))
            .filter(|key| !at.iter().any(|record| record.key == *key)),
    );
    if scope == Scope::Local {
        let project = records
            .iter()
            .filter(|record| record.scope == Scope::Project && record.here);
        wanted.extend(project.map(|record| record.key.as_str()));
    }
    let mut needed = HashSet::new();
    while let Some(key) = wanted.pop() {
        if !needed.insert(key) {
            continue;
        }
        if let Some(plugin) = plugin(key) {
            wanted.extend(plugin.dependencies.iter().map(String::as_str));
            let optional = plugin.optional.iter().map(String::as_str);
            wanted.extend(optional.filter(|key| records.iter().any(|record| record.key == *key)));
        }
    }
    let orphans: Vec<(String, String)> = auto
        .iter()
        .filter(|record| !needed.contains(record.key.as_str()))
        .map(|record| (record.key.clone(), record.version.clone()))
        .collect();
    match orphans.is_empty() {
        true => Unused::AllNeeded(auto.len()),
        false => Unused::Orphans(orphans),
    }
}

/// The names of the plugins that are on and depend on `key`.
pub fn dependents(key: &str, values: &EnabledPlugins, loaded: &[Loaded]) -> Vec<String> {
    loaded
        .iter()
        .filter(|plugin| plugin.key != key)
        .filter(|plugin| plugin.dependencies.iter().any(|needed| needed == key))
        .filter(|plugin| deciding(values, &plugin.key).is_some_and(|(_, on)| on))
        .map(|plugin| name(&plugin.key).to_owned())
        .collect()
}

/// What starts the `pluginConfigs` key of options set aside: `.set-aside/{holder}/{plugin}`.
const SET_ASIDE: &str = ".set-aside/";

/// Gives back the options set aside for `plugin` in `configs`, a settings file's `pluginConfigs`,
/// or deletes them with `discard`; says how many entries there were. Of two set aside for one key,
/// the later holder's values win, and a value the key has now wins over both.
pub fn restore(configs: &mut Map<String, Value>, plugin: &str, discard: bool) -> usize {
    let below = format!("{plugin}/");
    let mut held: Vec<(String, String)> = configs
        .keys()
        .filter_map(|key| {
            let (_, id) = key.strip_prefix(SET_ASIDE)?.split_once('/')?;
            (id == plugin || id.starts_with(&below)).then(|| (key.clone(), id.to_owned()))
        })
        .collect();
    held.sort();
    let mut kept: Map<String, Value> = Map::new();
    for (key, id) in &held {
        let Some(value) = configs.get(key).cloned() else {
            continue;
        };
        match kept.get_mut(id) {
            Some(earlier) => merge(earlier, value, true),
            None => {
                kept.insert(id.clone(), value);
            }
        }
    }
    configs.retain(|key, _| !held.iter().any(|(set_aside, _)| set_aside == key));
    if !discard {
        for (id, value) in kept {
            match configs.get_mut(&id) {
                Some(current) => {
                    merge(current, value, false);
                    *current = in_schema_order(current.take());
                }
                None => {
                    configs.insert(id, in_schema_order(value));
                }
            }
        }
    }
    held.len()
}

/// Adds `from` to the plugin's entry `into`: its options, and each MCP server's members, one by
/// one. A value `into` has stays unless `over`, and keeps its place either way.
fn merge(into: &mut Value, from: Value, over: bool) {
    let (Value::Object(into), Value::Object(from)) = (into, from) else {
        return;
    };
    for (member, value) in from {
        match (into.get_mut(&member), value) {
            (Some(Value::Object(options)), Value::Object(value)) if member == "options" => {
                fill(options, value, over)
            }
            (Some(Value::Object(servers)), Value::Object(value)) if member == "mcpServers" => {
                for (server, config) in value {
                    match (servers.get_mut(&server), config) {
                        (Some(Value::Object(found)), Value::Object(config)) => {
                            fill(found, config, over)
                        }
                        (_, config) => fill(servers, Map::from_iter([(server, config)]), over),
                    }
                }
            }
            (_, value) => fill(into, Map::from_iter([(member, value)]), over),
        }
    }
}

/// Adds the members of `from` to `into`. A member `into` has stays unless `over`, and keeps its
/// place either way.
fn fill(into: &mut Map<String, Value>, from: Map<String, Value>, over: bool) {
    for (member, value) in from {
        if over || !into.contains_key(&member) {
            into.insert(member, value);
        }
    }
}

/// A given back entry with `mcpServers` before `options`, as the settings schema has them.
fn in_schema_order(entry: Value) -> Value {
    let Value::Object(entry) = entry else {
        return entry;
    };
    let mut entries: Vec<(String, Value)> = entry.into_iter().collect();
    entries.sort_by_key(|(key, _)| match key.as_str() {
        "mcpServers" => 0,
        "options" => 1,
        _ => 2,
    });
    Value::Object(entries.into_iter().collect())
}
