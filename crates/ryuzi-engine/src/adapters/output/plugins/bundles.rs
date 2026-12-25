//! The bundles (`.mcpb`) of a plugin's servers, which an install unpacks into the `mcpb` folder of
//! the profile's plugins folder, or into the folder `RYUZI_PLUGIN_MCPB_DIR` names
//! (fixtures/extensions/plugin-cache-variables-print.json, bundle-*). Ryuzi starts no server of a
//! bundle yet.

use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::{json, Map, Value};

use super::{archive, manifest_path, read_json, read_object, stays_in, write_json};
use crate::adapters::output::{digest, files, process};

/// The folder of the unpacked bundles, for the plugins folder `folder`. A relative path in the
/// variable counts for nothing.
fn bundles_dir(folder: &Path) -> PathBuf {
    std::env::var_os("RYUZI_PLUGIN_MCPB_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| folder.join("mcpb"))
}

/// Unpacks the bundles that the manifest of the plugin `key` in `root` names. One that cannot be
/// read or unpacked is left out; the plugin is installed all the same.
pub(super) fn unpack(folder: &Path, root: &Path, key: &str) {
    let manifest = read_json(&manifest_path(root, "plugin.json")).unwrap_or_default();
    let named: Vec<&Value> = match manifest.get("mcpServers") {
        Some(Value::Array(servers)) => servers.iter().collect(),
        Some(server) => vec![server],
        None => return,
    };
    let bundles = named.into_iter().filter_map(Value::as_str).filter(|name| {
        let bundle = name.ends_with(".mcpb") || name.ends_with(".dxt");
        bundle && !name.starts_with("http://") && !name.starts_with("https://")
    });
    for name in bundles {
        let _ = one(&bundles_dir(folder), root, name, key);
    }
}

/// Unpacks the bundle `name` of the plugin `key` in `root` below `dir`, unless one of the same
/// content is there, and records where it came from.
fn one(dir: &Path, root: &Path, name: &str, key: &str) -> io::Result<()> {
    let file = root.join(name.strip_prefix("./").unwrap_or(name));
    if !stays_in(&file, root) {
        return Err(io::Error::other("a bundle outside its plugin"));
    }
    let (bytes, found) = (fs::read(&file)?, fs::metadata(&file)?);
    let hash = digest::sha256_hex(&bytes);
    let to = dir.join(&hash[..20]);
    if !to.is_dir() {
        let staging = dir.join(format!("{}.{}.partial", &hash[..20], std::process::id()));
        let _ = fs::remove_dir_all(&staging);
        let unpacked = archive::unpack(&bytes, &staging).and_then(|()| fs::rename(&staging, &to));
        if let Err(error) = unpacked {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    }
    let made = fs::metadata(root)?.created().ok();
    let place = format!("{}\0{}\0{name}", root.display(), milliseconds(made).floor());
    let place = digest::sha256_hex(place.as_bytes());
    let record = dir.join(format!("{}.metadata.json", &place[..16]));
    let before = read_object(&record).unwrap_or_default();
    let now = process::iso_time(process::now_ms());
    let same = before.get("contentHash").and_then(Value::as_str) == Some(&hash);
    let mut users = match before.get("pluginIds") {
        Some(Value::Array(users)) => users.clone(),
        _ => Vec::new(),
    };
    if !users.iter().any(|user| user == key) {
        users.push(key.into());
    }
    let cached = before.get("cachedAt").filter(|_| same).cloned();
    let record_of = json!({
        "source": name,
        "contentHash": hash,
        "extractedPath": to.display().to_string(),
        "cachedAt": cached.unwrap_or_else(|| now.clone().into()),
        "lastChecked": now,
        "sourceIdentity": identity(&file, &found),
        "pluginIds": users,
    });
    match record_of {
        Value::Object(members) => write_json(&record, &members),
        _ => write_json(&record, &Map::new()),
    }
}

fn milliseconds(time: Option<SystemTime>) -> f64 {
    let since = time.and_then(|time| time.duration_since(SystemTime::UNIX_EPOCH).ok());
    since.map_or(0.0, |since| since.as_nanos() as f64 / 1e6)
}

/// What tells the bundle from a later one at the same path: its number in the file system, its size
/// and when it was changed.
fn identity(file: &Path, found: &Metadata) -> String {
    let (_, number) = files::file_identity(file).unwrap_or_default();
    let changed = milliseconds(found.modified().ok());
    format!("{number}:{}:{changed}:{changed}", found.len())
}
