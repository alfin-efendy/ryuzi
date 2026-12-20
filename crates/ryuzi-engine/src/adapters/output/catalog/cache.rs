//! Disposable Model picker rows. Keep the order returned by the Provider and
//! only the effort fields the picker uses. A read never establishes freshness.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::super::{digest, process, profile};
use super::{Levels, MAX_LISTING_BYTES};
use crate::application::chat::CredentialMask;

pub struct Listing {
    pub options: Vec<String>,
    pub effort: BTreeMap<String, Levels>,
    pub codex_account: Option<String>,
}

pub struct Cache(PathBuf);

fn key(provider: &str, codex: Option<&str>) -> String {
    match codex {
        Some(id) => format!("{provider}:{}", digest::sha256_hex(id.as_bytes())),
        None => provider.to_owned(),
    }
}

pub fn safe_id(id: &str, mask: &CredentialMask) -> bool {
    !id.is_empty()
        && !id.contains('@')
        && !id.chars().any(char::is_control)
        && mask.redact(id) == id
}

impl Cache {
    pub(crate) fn new(dir: &Path) -> Self {
        Self(dir.join("model-catalogs.json"))
    }

    pub fn read(
        &self,
        provider: &str,
        codex: Option<&str>,
        mask: &CredentialMask,
    ) -> Option<Listing> {
        let cache = profile::read_cache(&self.0, MAX_LISTING_BYTES).ok()??;
        let entry = cache.get(&key(provider, codex))?;
        entry["fetchedAt"].as_u64()?;
        let mut options = Vec::new();
        let mut effort = BTreeMap::new();
        for row in entry["models"].as_array()? {
            let id = row["id"].as_str()?;
            if !safe_id(id, mask) {
                continue;
            }
            options.push(format!("{provider}::{id}"));
            if row.get("effortLevels").is_some() {
                let levels = Levels::parse(&json!({
                    "effortLevels": row["effortLevels"].as_array()?,
                    "defaultEffort": row["defaultEffort"],
                    "effortCaps": row["effortCaps"],
                }));
                effort.insert(id.to_owned(), levels);
            }
        }
        Some(Listing {
            options,
            effort,
            codex_account: codex.map(str::to_owned),
        })
    }

    pub fn save(&self, provider: &str, listing: &Listing, mask: &CredentialMask) {
        let prefix = format!("{provider}::");
        let models: Vec<_> = listing
            .options
            .iter()
            .filter_map(|selector| {
                let id = selector.strip_prefix(&prefix)?;
                if !safe_id(id, mask) {
                    return None;
                }
                let mut row = json!({"id": id});
                if let Some(levels) = listing.effort.get(id).filter(|l| !l.choices.is_empty()) {
                    row["effortLevels"] = json!(levels.choices);
                    if let Some(default) = levels.default.as_deref().and_then(|s| levels.resolve(s))
                    {
                        row["defaultEffort"] = Value::String(default);
                    }
                    let caps: BTreeMap<_, _> = levels
                        .caps
                        .iter()
                        .filter(|(_, v)| levels.choices.contains(v))
                        .collect();
                    if !caps.is_empty() {
                        row["effortCaps"] = json!(caps);
                    }
                }
                Some(row)
            })
            .collect();
        let name = key(provider, listing.codex_account.as_deref());
        let entry = json!({"fetchedAt": process::now_ms(), "models": models});
        let _ = profile::update_cache(&self.0, MAX_LISTING_BYTES, |cache| {
            cache.insert(name, entry);
        });
    }

    pub(crate) fn remove(&self, provider: &str, codex: Option<&str>) {
        if self.0.exists() {
            let _ = profile::update_cache(&self.0, MAX_LISTING_BYTES, |cache| {
                cache.remove(&key(provider, codex));
            });
        }
    }
}
