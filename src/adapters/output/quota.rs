//! Rate-limit observations from native responses. No request is sent to fill this cache.
//! An API rate window is distinct from a subscription balance or reset credit.
use super::{http::Response, profile};
use crate::application::{
    chat::Credential,
    combo::{QuotaSnapshot, QuotaWindow},
};
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

const LIFETIME: u64 = 300;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn scope(provider: &str, key: &Credential) -> Option<String> {
    Some(format!(
        "{provider}:{}:{}",
        key.account_id.as_ref()?,
        key.revision.as_ref()?
    ))
}

fn reset_time(provider: &str, text: &str, at: u64) -> Option<u64> {
    if provider == "anthropic" {
        let date = OffsetDateTime::parse(text, &Rfc3339).ok()?;
        return date.unix_timestamp().try_into().ok();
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
    if seconds <= 0. || seconds > 31_536_000. {
        return None;
    }
    at.checked_add(seconds.ceil() as u64)
}

pub fn observe(provider: &str, key: &Credential, model: &str, response: &Response) {
    let Some(scope) = scope(provider, key) else {
        return;
    };
    if !matches!(response.status, 200 | 429)
        || model.is_empty()
        || model.len() > 256
        || model.chars().any(char::is_control)
    {
        return;
    }
    let Some(dir) = profile::data_dir() else {
        return;
    };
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
        return;
    }
    let _ = profile::update_object(&dir.join("rate-limits.json"), |cache| {
        cache.retain(|_, row| {
            fresh(row, at)
                || row["windows"]
                    .as_object()
                    .is_some_and(|w| w.values().any(|v| blocked(v, at)))
        });
        let name = format!("{scope}:{model}");
        if let Some(previous) = cache.get(&name).and_then(|row| row["windows"].as_object()) {
            for (kind, reading) in previous {
                if blocked(reading, at) && !windows.contains_key(kind) {
                    windows.insert(kind.clone(), reading.clone());
                }
            }
        }
        cache.insert(name, json!({"at":at,"windows":windows}));
    });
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
        if row["at"].as_u64().is_none_or(|t| t > at)
            || model.chars().any(char::is_control)
            || model.len() > 256
        {
            continue;
        }
        for kind in ["requests", "tokens", "input-tokens", "output-tokens"] {
            let window = &row["windows"][kind];
            let (Some(left), Some(limit)) = (window["left"].as_u64(), window["limit"].as_u64())
            else {
                continue;
            };
            let reset = window["reset"].as_u64();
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
                age: at - row["at"].as_u64().unwrap(),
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
    fn provider_reset_formats_are_distinct_and_invalid_dates_are_unknown() {
        assert_eq!(reset_time("openai", "1m2s500ms", 3), Some(66));
        assert_eq!(reset_time("anthropic", "1970-01-01T00:01:00Z", 3), Some(60));
        assert_eq!(reset_time("anthropic", "1m", 3), None);
        assert_eq!(reset_time("openai", "1m junk", 3), None);
        assert!(!fresh(&json!({"at":1}), 301));
        assert!(!fresh(&json!({"at":3}), 1));
    }
}
