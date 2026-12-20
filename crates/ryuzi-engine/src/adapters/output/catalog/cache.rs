//! Disposable Model picker rows in Provider order. Go also needs the selected
//! route and limits for a choice made during refresh. A read never establishes freshness.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::super::opencode::OpenCodeGo;
use super::super::{digest, process, profile};
use super::{go, Levels, MAX_LISTING_BYTES};
use crate::application::chat::{Credential, CredentialMask};

#[derive(Default)]
pub struct Listing {
    pub go: Option<(Credential, Vec<go::Model>)>,
    pub options: Vec<String>,
    pub effort: BTreeMap<String, Levels>,
    pub codex_account: Option<String>,
}

impl Listing {
    pub fn go(key: Credential, rows: Vec<go::Model>) -> Self {
        Self {
            options: rows
                .iter()
                .map(|m| format!("{}::{}", OpenCodeGo::ID, m.id))
                .collect(),
            go: Some((key, rows)),
            ..Self::default()
        }
    }
}

// Retain the selected route, never a service URL or account configuration.
// Decode through the same eligibility checks as a fresh Go catalog.
pub(super) fn go_row(m: &go::Model) -> Value {
    let api = match m.api {
        go::Api::ChatCompletions => "chat-completions",
        go::Api::Responses => "responses",
        go::Api::Messages => "messages",
        go::Api::GenerateContent => "generate-content",
    };
    json!({
        "id":m.id, "name":m.name, "family":m.family, "created":m.created, "owned_by":m.owned_by,
        "go":{"training":m.training, "zdr":m.zdr, "limited_regions":m.limited_regions,
              "monthly_usage":m.monthly_usage},
        "limit":{"context":m.limits.context_window, "output":m.limits.max_output_tokens,
                 "input":m.max_input_tokens},
        "capabilities":{"tools":{"supported":m.tools}},
        "effortLevels":m.effort,
        "cost":{"text":{"input":{"price":m.input_price},"output":{"price":m.output_price}}},
        "api":{(api):{"compatibility":{"max_tokens_field":m.max_tokens_field,
                                       "reasoning_field":m.reasoning_field},
                      "capabilities":m.api_capabilities}}
    })
}

fn safe_go_row(row: &Value, mask: &CredentialMask) -> bool {
    match row {
        Value::String(s) => s.is_empty() || safe_id(s, mask),
        Value::Array(items) => items.iter().all(|item| safe_go_row(item, mask)),
        Value::Object(map) => map
            .iter()
            .all(|(k, v)| safe_id(k, mask) && safe_go_row(v, mask)),
        _ => true,
    }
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
        selected: &Credential,
        mask: &CredentialMask,
    ) -> Option<Listing> {
        let cache = profile::read_cache(&self.0, MAX_LISTING_BYTES).ok()??;
        let codex = (provider == "openai")
            .then(|| super::codex_account(selected))
            .flatten();
        let entry = cache.get(&key(provider, codex))?;
        entry["fetchedAt"].as_u64()?;
        if provider == OpenCodeGo::ID {
            if entry["goScope"] != go::Scope::cache_tag(selected)? {
                return None;
            }
            let mut rows = Vec::new();
            for row in entry["models"].as_array()? {
                if !safe_go_row(row, mask) {
                    continue;
                }
                let mut model = go::model(row)?;
                model.effort = row["effortLevels"]
                    .as_array()?
                    .iter()
                    .map(|v| Some(v.as_str()?.to_owned()))
                    .collect::<Option<_>>()?;
                rows.push(model);
            }
            return (!rows.is_empty()).then(|| Listing::go(selected.clone(), rows));
        }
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
            go: None,
            options,
            effort,
            codex_account: codex.map(str::to_owned),
        })
    }

    pub fn save(&self, provider: &str, listing: &Listing, mask: &CredentialMask) {
        let entry = if let Some((selected, rows)) = &listing.go {
            let Some(tag) = go::Scope::cache_tag(selected) else {
                return;
            };
            let models: Vec<_> = rows
                .iter()
                .map(go_row)
                .filter(|row| safe_go_row(row, mask))
                .collect();
            json!({"fetchedAt": process::now_ms(), "models": models, "goScope": tag})
        } else {
            json!({"fetchedAt": process::now_ms(), "models": Self::models(provider, listing, mask)})
        };
        let name = key(provider, listing.codex_account.as_deref());
        let _ = profile::update_cache(&self.0, MAX_LISTING_BYTES, |cache| {
            cache.insert(name, entry);
        });
    }

    fn models(provider: &str, listing: &Listing, mask: &CredentialMask) -> Vec<Value> {
        let prefix = format!("{provider}::");
        listing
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
            .collect()
    }

    pub fn remove(&self, provider: &str, codex: Option<&str>) {
        if self.0.exists() {
            let _ = profile::update_cache(&self.0, MAX_LISTING_BYTES, |cache| {
                cache.remove(&key(provider, codex));
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn go_cache_preserves_the_route_only_for_the_same_account_revision_and_org() {
        let scratch = profile::tests::Scratch::new("go-cache-scope");
        let cache = Cache::new(&scratch.0);
        let mask = CredentialMask::default();
        let provider = OpenCodeGo::ID;
        let grant = |account: &str, revision: &str, org: &str| {
            let mut key = Credential::oauth(
                json!({"plan_provider":provider,"access_token":"test-go-access","org_id":org}),
                Some(account.into()),
            )
            .unwrap();
            key.revision = Some(revision.into());
            key
        };
        let key = grant("local-id", "first", "test-org");
        let model = go::model(&json!({
            "id":"m/x::1","api":{"responses":{}},"limit":{"output":123},
            "capabilities":{"reasoning":{"effort":["adaptive","high"]}}
        }))
        .unwrap();
        cache.save(provider, &Listing::go(key.clone(), vec![model]), &mask);
        let listing = cache.read(provider, &key, &mask).unwrap();
        let (_, rows) = listing.go.unwrap();
        assert_eq!(rows[0].api, go::Api::Responses);
        assert_eq!(rows[0].limits.max_output_tokens, Some(123));
        assert_eq!(rows[0].effort, ["adaptive", "high"]);
        for other in [
            grant("other", "first", "test-org"),
            grant("local-id", "next", "test-org"),
            grant("local-id", "first", "other-org"),
            Credential::api_key("test-go-key-0001"),
        ] {
            assert!(cache.read(provider, &other, &mask).is_none());
        }
        let text = std::fs::read_to_string(scratch.0.join("model-catalogs.json")).unwrap();
        for private in ["local-id", "first", "test-org", "test-go-access"] {
            assert!(!text.contains(private));
        }
    }
}
