//! Rate-limit observations from native responses. No request is sent to fill this cache.
//! An API rate window is distinct from a subscription balance or reset credit.
use super::{http::Response, profile};
use crate::application::{
    chat::{accounts::Known, ComboLimits, Credential},
    combo::{QuotaSnapshot, QuotaWindow},
};
use crate::domain::account_limit::{self, Reached};
use serde_json::{json, Value};
use std::time::UNIX_EPOCH;
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const LIFETIME: u64 = 300;

fn now() -> u64 {
    super::process::unix_now()
}

/// The account's own limit that a refusal claims as `claim` and says resets at `reset`.
pub(super) fn reached(claim: &str, reset: Option<u64>) -> Reached {
    Reached {
        window: account_limit::window(claim),
        reset,
        at: reset.map(|at| account_limit::when(at, now(), super::process::local_offset_ms)),
    }
}

fn scope(provider: &str, key: &Credential) -> Option<String> {
    Some(format!(
        "{provider}:{}:{}",
        key.account_id.as_ref()?,
        key.revision.as_ref()?
    ))
}

/// The longest a limit is remembered for, and the furthest a subscription reset is believed.
pub(super) const MAX_WAIT: u64 = 8 * 86400;
/// `combo-limits.json` larger than this is ignored and replaced at the next save.
const MAX_BYTES: u64 = 1 << 20;
/// The saved limits kept at most: those resetting soonest.
const MAX_ENTRIES: usize = 1000;
type Entries = serde_json::Map<String, Value>;

#[derive(Debug, Default, Clone)]
pub(super) struct Deadlines {
    path: Option<std::path::PathBuf>,
    entries: std::sync::Arc<std::sync::Mutex<Entries>>,
}

pub(super) fn combo_limits(dir: std::path::PathBuf) -> Option<Box<dyn ComboLimits>> {
    let path = dir.join("combo-limits.json");
    let entries = profile::read_cache(&path, MAX_BYTES)
        .ok()
        .flatten()
        .unwrap_or_default();
    Some(Box::new(Deadlines {
        path: Some(path),
        entries: std::sync::Mutex::new(entries).into(),
    }))
}

fn deadline_key(provider: &str, key: &Credential, model: Option<&str>) -> Option<String> {
    // The public free target has no account identifier, so its limits are never remembered.
    let id = key.account_id.as_deref().filter(|id| !id.is_empty())?;
    let revision = key.revision.as_deref().filter(|rev| !rev.is_empty())?;
    Some(json!([provider, id, revision, model]).to_string())
}

fn active(value: &Value, at: u64) -> bool {
    match (value["at"].as_u64(), value["reset"].as_u64()) {
        (Some(observed), Some(reset)) => {
            observed <= at && at < reset && reset - observed <= MAX_WAIT
        }
        _ => false,
    }
}

impl ComboLimits for Deadlines {
    fn blocked(&self, provider: &str, key: &Credential, model: &str) -> bool {
        let at = now();
        let entries = self.entries.lock().unwrap();
        [None, Some(model)].into_iter().any(|scope| {
            deadline_key(provider, key, scope)
                .and_then(|name| entries.get(&name))
                .is_some_and(|value| active(value, at))
        })
    }

    fn known(&self, provider: &str, key: &Credential, model: &str) -> Vec<Known> {
        let Some(account) = deadline_key(provider, key, None) else {
            return Vec::new();
        };
        let one = deadline_key(provider, key, Some(model));
        let of_account = account.trim_end_matches("null]");
        let at = now();
        let path = self.path.as_ref();
        let saved = path.and_then(|path| profile::read_cache(path, MAX_BYTES).ok().flatten());
        let entries = self.entries.lock().unwrap();
        // The last one seen of each, in this run or in another.
        let mut last = std::collections::BTreeMap::<&String, &Value>::new();
        for (name, value) in entries.iter().chain(saved.iter().flatten()) {
            let seen = |value: &Value| value["at"].as_u64();
            let newest = last.entry(name).or_insert(value);
            if seen(value) > seen(newest) {
                *newest = value;
            }
        }
        (last.into_iter())
            .filter(|(name, value)| name.starts_with(of_account) && active(value, at))
            .filter(|(name, value)| match value["family"].as_str() {
                Some(family) => account_limit::is_of(model, family),
                None => **name == account || Some(*name) == one.as_ref(),
            })
            .filter_map(|(name, value)| {
                Some(Known {
                    until: value["reset"].as_u64()?,
                    seen: value["at"].as_u64()?,
                    levels: false,
                    of_model: *name != account || value["family"].is_string(),
                })
            })
            .collect()
    }

    fn remember_of(
        &self,
        provider: &str,
        key: &Credential,
        model: Option<&str>,
        family: Option<&str>,
        reset: u64,
    ) {
        let Some(name) = deadline_key(provider, key, model) else {
            return;
        };
        let update = |entries: &mut Entries| {
            let at = now();
            entries.retain(|_, value| active(value, at));
            if reset > at {
                let reset = reset.min(at + MAX_WAIT);
                let mut entry = json!({"at":at,"reset":reset});
                if let Some(family) = family {
                    entry["family"] = family.into();
                }
                entries.insert(name.clone(), entry);
            }
            if entries.len() > MAX_ENTRIES {
                let mut order: Vec<(u64, String)> = entries
                    .iter()
                    .map(|(name, value)| {
                        (value["reset"].as_u64().unwrap_or(u64::MAX), name.clone())
                    })
                    .collect();
                order.sort_unstable();
                for (_, name) in order.into_iter().skip(MAX_ENTRIES) {
                    entries.remove(&name);
                }
            }
        };
        let mut entries = self.entries.lock().unwrap();
        if let Some(path) = &self.path {
            if let Ok(saved) = profile::update_cache(path, MAX_BYTES, update) {
                // Keep limits that an earlier update could not save.
                entries.extend(saved);
            }
        }
        update(&mut entries);
    }
}

fn reset_time(provider: &str, text: &str, at: u64) -> Option<u64> {
    if provider == "anthropic" {
        let date = OffsetDateTime::parse(text, &Rfc3339).ok()?;
        return Some(
            u64::try_from(date.unix_timestamp())
                .ok()?
                .min(at.saturating_add(MAX_WAIT)),
        );
    }
    let mut rest = text;
    let mut seconds = 0.0;
    while !rest.is_empty() {
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.')?;
        let value = rest[..end].parse::<f64>().ok()?;
        rest = &rest[end..];
        let (unit, factor) = [
            ("ms", 0.001),
            ("s", 1.),
            ("m", 60.),
            ("h", 3600.),
            ("d", 86400.),
        ]
        .into_iter()
        .find(|(u, _)| rest.starts_with(u))?;
        seconds += value * factor;
        rest = &rest[unit.len()..];
    }
    if seconds <= 0. || !seconds.is_finite() {
        return None;
    }
    at.checked_add((seconds.ceil() as u64).min(MAX_WAIT))
}

pub fn observe(
    provider: &str,
    key: &Credential,
    model: &str,
    response: &Response,
) -> Option<crate::domain::turn::Limit> {
    let scope = scope(provider, key)?;
    if !matches!(response.status, 200 | 429)
        || model.is_empty()
        || model.len() > 256
        || model.chars().any(char::is_control)
    {
        return None;
    }
    let dir = profile::data_dir()?;
    let at = now();
    let mut windows = serde_json::Map::new();
    for kind in ["requests", "tokens", "input-tokens", "output-tokens"] {
        let header = |field: &str| {
            let name = if provider == "anthropic" {
                format!("anthropic-ratelimit-{kind}-{field}")
            } else {
                format!("x-ratelimit-{field}-{kind}")
            };
            response.header(&name)
        };
        let number = |name| header(name)?.parse::<u64>().ok();
        let (Some(limit), Some(left)) = (number("limit"), number("remaining")) else {
            continue;
        };
        if limit == 0 || left > limit {
            continue;
        }
        let reset = header("reset").and_then(|s| reset_time(provider, s, at));
        windows.insert(
            kind.into(),
            json!({"left":left,"limit":limit,"reset":reset}),
        );
    }
    if windows.is_empty() {
        return None;
    }
    let model_limit = windows
        .values()
        .filter(|window| response.status == 429 && blocked(window, at))
        .filter_map(|window| window["reset"].as_u64())
        .max()
        .map(|reset| crate::domain::turn::Limit {
            claim: "model".into(),
            reset: Some(reset),
        });
    let _ = profile::update_object(&dir.join("rate-limits.json"), |cache| {
        cache.retain(|_, row| {
            fresh(row, at)
                || row["windows"]
                    .as_object()
                    .is_some_and(|w| w.values().any(|v| blocked(v, at)))
        });
        let name = format!("{scope}:{model}");
        if let Some(previous) = cache
            .get(&name)
            .filter(|row| row["at"].as_u64().is_some_and(|t| t <= at))
            .and_then(|row| row["windows"].as_object())
        {
            for (kind, reading) in previous {
                if blocked(reading, at) && !windows.contains_key(kind) {
                    windows.insert(kind.clone(), reading.clone());
                }
            }
        }
        cache.insert(name, json!({"at":at,"windows":windows}));
    });
    model_limit
}

fn blocked(window: &Value, at: u64) -> bool {
    window["left"].as_u64() == Some(0) && window["reset"].as_u64().is_some_and(|t| t > at)
}

fn fresh(row: &Value, at: u64) -> bool {
    row["at"]
        .as_u64()
        .and_then(|t| at.checked_sub(t))
        .is_some_and(|age| age < LIFETIME)
}

struct Reading {
    model: String,
    kind: String,
    left: u64,
    limit: u64,
    reset: Option<u64>,
    age: u64,
}

fn read(provider: &str, key: &Credential, at: u64) -> Vec<Reading> {
    let mut readings = Vec::new();
    let Some(scope) = scope(provider, key) else {
        return readings;
    };
    let Some(dir) = profile::data_dir() else {
        return readings;
    };
    let Some(Value::Object(cache)) = std::fs::read(dir.join("rate-limits.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
    else {
        return readings;
    };
    let prefix = format!("{scope}:");
    for (name, row) in cache {
        let Some(model) = name.strip_prefix(&prefix) else {
            continue;
        };
        let Some(observed) = row["at"].as_u64().filter(|t| *t <= at) else {
            continue;
        };
        if model.chars().any(char::is_control) || model.len() > 256 {
            continue;
        }
        for kind in ["requests", "tokens", "input-tokens", "output-tokens"] {
            let window = &row["windows"][kind];
            let (Some(left), Some(limit)) = (window["left"].as_u64(), window["limit"].as_u64())
            else {
                continue;
            };
            let reset = window["reset"]
                .as_u64()
                .map(|t| t.min(observed.saturating_add(MAX_WAIT)));
            if (!fresh(&row, at) && !blocked(window, at))
                || limit == 0
                || left > limit
                || reset.is_some_and(|t| t <= at)
            {
                continue;
            }
            readings.push(Reading {
                model: model.into(),
                kind: kind.into(),
                left,
                limit,
                reset,
                age: at - observed,
            });
        }
    }
    readings
}

pub fn snapshot(provider: &str, key: &Credential, model: &str) -> Option<QuotaSnapshot> {
    let r = read(provider, key, now())
        .into_iter()
        .filter(|r| r.model == model)
        .min_by(|a, b| {
            (u128::from(a.left) * u128::from(b.limit))
                .cmp(&(u128::from(b.left) * u128::from(a.limit)))
        })?;
    Some(QuotaSnapshot {
        overall: QuotaWindow {
            remaining: Some(r.left as f64 / r.limit as f64),
            reset_at: r
                .reset
                .and_then(|t| UNIX_EPOCH.checked_add(std::time::Duration::from_secs(t))),
            saturated: false,
        },
        ..Default::default()
    })
}

pub fn report(provider: &str, label: &str, key: &Credential) -> String {
    let at = now();
    let mut text = format!("{provider} account {label} · API rate limits\n");
    let rows = read(provider, key, at);
    if rows.is_empty() {
        text.push_str(
            "No fresh rate-limit headers. A model request may supply them and may incur charges.\n",
        );
    }
    for r in rows {
        let reset = r
            .reset
            .map_or_else(|| "unknown".into(), |t| format!("in {}s", t - at));
        text.push_str(&format!(
            "{} · {}/{} {} remaining · reset {} · observed {}s ago\n",
            r.model, r.left, r.limit, r.kind, reset, r.age
        ));
    }
    if key.authorization.is_some() {
        text.push_str("Subscription quota and reset credits are separate. Review usage at https://chatgpt.com/settings/usage\n");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combo_corrupt_limits_recover_and_newer_observations_win() {
        let dir = profile::tests::Scratch::new("combo-corrupt");
        let path = dir.0.join("combo-limits.json");
        let mut key = Credential::api_key("unused");
        key.account_id = Some("work".into());
        key.revision = Some("first".into());
        let name = deadline_key("openai", &key, None).unwrap();
        std::fs::write(&path, "{").unwrap();
        let cache = combo_limits(dir.0.clone()).unwrap();
        assert!(!cache.blocked("openai", &key, "alpha"));
        cache.remember("openai", &key, None, now() + 3_153_600_000);
        assert!(combo_limits(dir.0.clone())
            .unwrap()
            .blocked("openai", &key, "alpha"));
        let read = || profile::read_object(&path, false).unwrap()[&name].clone();
        let entry = read();
        let at = entry["at"].as_u64().unwrap();
        assert_eq!(entry["reset"], at + 8 * 86400);
        assert!(!active(&entry, at - 1));
        let sooner = now() + 60;
        cache.remember("openai", &key, None, sooner);
        assert_eq!(read()["reset"], sooner);
    }

    /// A weekly limit of one Model family keeps the account from that family alone, whoever wrote
    /// it. A Combo goes on passing the account over for all its Models (ADR 0101).
    #[test]
    fn combo_limits_of_a_family_tell_the_switch_which_one_it_is() {
        let dir = profile::tests::Scratch::new("combo-family");
        let mut key = Credential::api_key("unused");
        key.account_id = Some("work".into());
        key.revision = Some("first".into());
        let cache = combo_limits(dir.0.clone()).unwrap();
        let reset = now() + 600;
        let until = |cache: &dyn ComboLimits, model: &str| {
            let known = cache.known("anthropic", &key, model).into_iter();
            known.map(|known| (known.until, known.of_model)).max()
        };
        cache.remember_of("anthropic", &key, None, Some("opus"), reset);
        let other = combo_limits(dir.0.clone()).unwrap();
        for cache in [&cache, &other] {
            assert_eq!(until(&**cache, "claude-opus-5-5"), Some((reset, true)));
            assert_eq!(until(&**cache, "claude-sonnet-5"), None);
            assert!(cache.blocked("anthropic", &key, "claude-sonnet-5"));
        }
        // One that the switch wrote for the Model it asked keeps off the family's other ones.
        key.account_id = Some("spare".into());
        let asked = Some("claude-opus-5-5");
        cache.remember_of("anthropic", &key, asked, Some("opus"), reset);
        let known = |key: &Credential, model: &str| cache.known("anthropic", key, model).len();
        assert_eq!(
            (
                known(&key, "claude-opus-4-8"),
                known(&key, "claude-sonnet-5")
            ),
            (1, 0)
        );
        assert!(!cache.blocked("anthropic", &key, "claude-opus-4-8"));
        // Any other limit is the account's.
        cache.remember("anthropic", &key, None, reset);
        assert_eq!(known(&key, "claude-sonnet-5"), 1);
        key.account_id = Some("spar".into());
        assert!(cache.known("anthropic", &key, "claude-opus-5-5").is_empty());
    }

    #[test]
    fn combo_limits_ignore_an_oversized_or_foreign_file_and_keep_the_soonest_thousand() {
        let dir = profile::tests::Scratch::new("combo-bounded");
        let path = dir.0.join("combo-limits.json");
        let mut key = Credential::api_key("unused");
        key.account_id = Some("work".into());
        key.revision = Some("first".into());
        let at = now();
        let name = deadline_key("openai", &key, None).unwrap();
        let blocking = json!({ name.clone(): {"at":at,"reset":at + 300} });
        let mut oversized = blocking.clone();
        oversized["padding"] = json!("x".repeat(MAX_BYTES as usize));
        for contents in [oversized.to_string(), json!([blocking]).to_string()] {
            std::fs::write(&path, contents).unwrap();
            let cache = combo_limits(dir.0.clone()).unwrap();
            assert!(!cache.blocked("openai", &key, "one"));
            cache.remember("anthropic", &key, None, now() + 60);
            let saved = profile::read_object(&path, false).unwrap();
            assert_eq!(saved.len(), 1);
            assert!(!saved.contains_key(&name));
        }
        // Expired entries go first, then those resetting latest lose their place.
        let mut many = Entries::new();
        many.insert("expired".into(), json!({"at":at - 600,"reset":at - 300}));
        for n in 0..MAX_ENTRIES as u64 {
            many.insert(format!("late {n}"), json!({"at":at,"reset":at + 1000 + n}));
        }
        std::fs::write(&path, Value::Object(many).to_string()).unwrap();
        let cache = combo_limits(dir.0.clone()).unwrap();
        cache.remember("openai", &key, None, now() + 60);
        let saved = profile::read_object(&path, false).unwrap();
        assert_eq!(saved.len(), MAX_ENTRIES);
        assert!(saved.contains_key(&name));
        assert!(!saved.contains_key("expired"));
        assert!(saved.contains_key("late 998"));
        assert!(!saved.contains_key(&format!("late {}", MAX_ENTRIES - 1)));
        assert!(cache.blocked("openai", &key, "one"));
    }

    #[test]
    fn combo_remembers_a_model_limit_when_the_cache_update_fails() {
        let dir = profile::tests::Scratch::new("combo-unsaved");
        let cache = combo_limits(dir.0.clone()).unwrap();
        let path = dir.0.join("combo-limits.json");
        std::fs::create_dir(&path).unwrap();
        let mut key = Credential::api_key("unused");
        key.account_id = Some("work".into());
        key.revision = Some("first".into());
        cache.remember("openai", &key, Some("alpha"), now() + 60);
        assert!(cache.blocked("openai", &key, "alpha"));
        assert!(!cache.blocked("openai", &key, "beta"));
        key.account_id = Some("other".into());
        assert!(!cache.blocked("openai", &key, "alpha"));

        std::fs::remove_dir(&path).unwrap();
        cache.remember("openai", &key, Some("alpha"), now() + 60);
        let saved = combo_limits(dir.0.clone()).unwrap();
        assert!(saved.blocked("openai", &key, "alpha"));
        key.account_id = Some("work".into());
        assert!(cache.blocked("openai", &key, "alpha"));
        assert!(!saved.blocked("openai", &key, "alpha"));
    }

    #[test]
    fn combo_memory_is_local_and_public_limits_are_not_saved() {
        use crate::adapters::output::credentials::Memory;
        use crate::application::chat::CredentialStore;
        let store = Memory::default();
        let cache = store.combo_limits().unwrap();
        let mut key = Credential::api_key("synthetic-key");
        cache.remember("opencode-free", &key, None, now() + 30);
        assert!(!cache.blocked("opencode-free", &key, "one"));
        key.account_id = Some("work".into());
        key.revision = Some("rev".into());
        cache.remember("anthropic", &key, None, now() + 30);
        assert!(store
            .combo_limits()
            .unwrap()
            .blocked("anthropic", &key, "one"));
        assert!(!Memory::default()
            .combo_limits()
            .unwrap()
            .blocked("anthropic", &key, "one"));
        assert_eq!(
            reset_time("anthropic", "2199-01-01T00:00:00Z", 1),
            Some(1 + MAX_WAIT)
        );
    }

    #[test]
    fn combo_concurrent_deadlines_merge_without_crossing_account_or_revision() {
        let dir = profile::tests::Scratch::new("combo-deadlines");
        let mut key = Credential::api_key("unused");
        key.account_id = Some("work".into());
        key.revision = Some("first".into());
        let reset = now() + 300;
        let barrier = std::sync::Barrier::new(2);
        std::thread::scope(|scope| {
            for provider in ["openai", "anthropic"] {
                let cache = combo_limits(dir.0.clone()).unwrap();
                let key = &key;
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    cache.remember(provider, key, None, reset);
                });
            }
        });
        let cache = combo_limits(dir.0.clone()).unwrap();
        assert!(cache.blocked("openai", &key, "first"));
        assert!(cache.blocked("openai", &key, "another"));
        assert!(cache.blocked("anthropic", &key, "first"));
        assert!(!cache.blocked("antigravity", &key, "first"));
        key.revision = Some("replacement".into());
        assert!(!cache.blocked("openai", &key, "first"));
        key.revision = Some("first".into());
        key.account_id = Some("other".into());
        assert!(!cache.blocked("openai", &key, "first"));
    }

    #[test]
    fn provider_reset_formats_are_distinct_and_invalid_dates_are_unknown() {
        assert_eq!(reset_time("openai", "1m2s500ms", 3), Some(66));
        assert_eq!(reset_time("anthropic", "1970-01-01T00:01:00Z", 3), Some(60));
        assert_eq!(reset_time("anthropic", "1m", 3), None);
        assert_eq!(reset_time("openai", "1m junk", 3), None);
        assert!(!fresh(&json!({"at":1}), 301));
        assert!(!fresh(&json!({"at":3}), 1));
    }
}
