//! The folders that `RYUZI_PLUGIN_SEED_DIR` names: marketplaces and plugin copies that an image or
//! an administrator prepared, which a session registers and reads and nothing changes
//! (fixtures/extensions/plugin-cache-variables-print.json, seed-*).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use super::marketplaces::listed_elsewhere;
use super::{
    from_home, inside, known_marketplaces, manifest_path, plugins_dir, read_object, write_json,
};
use crate::adapters::output::{profile, safe_mode, settings};
use crate::domain::plugin::{self, name, Scope};

/// The seed folders, as the variable lists them.
pub(super) fn folders() -> Vec<PathBuf> {
    let listed = std::env::var("RYUZI_PLUGIN_SEED_DIR").unwrap_or_default();
    let separator = if cfg!(windows) { ';' } else { ':' };
    listed
        .split(separator)
        .filter(|folder| !folder.is_empty())
        .map(|folder| match cfg!(windows) {
            // One spelling, as the paths below it have.
            true => from_home(&folder.replace('/', "\\")),
            false => from_home(folder),
        })
        .collect()
}

/// The seed folder that holds the marketplace at `location`.
pub(super) fn holding(location: &Path) -> Option<PathBuf> {
    folders().into_iter().find(|seed| inside(location, seed))
}

/// Registers the marketplaces of the seed folders for the session that begins in `workspace`: each
/// that is there, from the first folder that has it. What the user added or declares under the same
/// name stays. With an enabled plugin that is not installed, an empty list of installs is made.
/// Nothing is registered in safe mode.
pub fn register(workspace: &Path) {
    if safe_mode::on() {
        return;
    }
    let seeds = folders();
    let Some(folder) = profile::data_dir()
        .as_deref()
        .map(plugins_dir)
        .filter(|_| !seeds.is_empty())
    else {
        return;
    };
    let file = folder.join("known_marketplaces.json");
    let Ok(mut known) = known_marketplaces(&file) else {
        return;
    };
    let mut changed = false;
    let mut seen = Vec::new();
    for seed in &seeds {
        let offered = read_object(&seed.join("known_marketplaces.json")).unwrap_or_default();
        for (name, entry) in offered {
            let Some(source) = entry.get("source").filter(|source| source.is_object()) else {
                continue;
            };
            let location = seed.join("marketplaces").join(&name);
            if !name::is_plain_folder(&name)
                || seen.contains(&name)
                || !manifest_path(&location, "marketplace.json").is_file()
            {
                continue;
            }
            let record = json!({
                "source": source,
                "installLocation": location.display().to_string(),
                "lastUpdated": entry.get("lastUpdated"),
                "autoUpdate": false,
            });
            let users = known.get(&name).is_some_and(|known| {
                let at = known.get("installLocation").and_then(Value::as_str);
                at.is_none_or(|at| !seeds.iter().any(|seed| inside(Path::new(at), seed)))
            });
            let declared = listed_elsewhere(workspace, &name, source).is_some();
            if !users && !declared && known.get(&name) != Some(&record) {
                known.insert(name.clone(), record);
                changed = true;
            }
            seen.push(name);
        }
    }
    if changed {
        let _ = fs::create_dir_all(&folder).and_then(|()| write_json(&file, &known));
    }
    let installed = folder.join("installed_plugins.json");
    if !installed.exists() && wants_a_plugin(workspace, &known) {
        let mut empty = Map::new();
        empty.insert("version".into(), 2.into());
        empty.insert("plugins".into(), json!({}));
        let _ = write_json(&installed, &empty);
    }
}

/// Whether the settings of `workspace` turn on a plugin of a marketplace in `known`.
fn wants_a_plugin(workspace: &Path, known: &Map<String, Value>) -> bool {
    let enabled = settings::enabled_plugins(workspace, profile::data_dir().as_deref());
    let of_known = |key: &str| {
        key.rsplit_once('@')
            .is_some_and(|(_, market)| known.contains_key(market))
    };
    [Scope::User, Scope::Project, Scope::Local]
        .iter()
        .filter_map(|scope| enabled.iter().find(|(file, _)| file == scope))
        .flat_map(|(_, entries)| entries)
        .any(|(key, _)| of_known(key) && plugin::deciding(&enabled, key).is_some_and(|(_, on)| on))
}

/// The copy that a seed folder has of the plugin `name` of `market` at `version`, else the only
/// copy a seed folder has of it.
pub(super) fn copy(market: &str, name: &str, version: Option<&str>) -> Option<PathBuf> {
    let seeds = folders();
    let [market, name, version] = plugin::cache_folder(market, name, version);
    let places: Vec<PathBuf> = seeds
        .iter()
        .map(|seed| seed.join("cache").join(&market).join(&name))
        .collect();
    let exact = places.iter().map(|place| place.join(&version));
    exact.into_iter().find(|copy| copy.is_dir()).or_else(|| {
        places.iter().find_map(|place| {
            let entries = fs::read_dir(place).ok()?;
            let mut copies = entries
                .filter_map(|entry| Some(entry.ok()?.path()))
                .filter(|path| path.is_dir());
            copies.next().filter(|_| copies.next().is_none())
        })
    })
}
