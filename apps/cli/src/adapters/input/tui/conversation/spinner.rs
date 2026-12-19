//! The spinner row's verb and the tip row under it, as the settings `spinnerVerbs`,
//! `spinnerTipsEnabled` and `spinnerTipsOverride` and the global state file's `btwUseCount` set
//! them (fixtures/terminal/spinner-settings-120x40.json, turn-spinner-row-120x40.json).

use std::collections::hash_map::RandomState;
use std::fs;
use std::hash::BuildHasher;
use std::path::Path;
use std::time::Duration;

use serde_json::{Map, Value};

use crate::adapters::output::{profile, settings};

/// The verb when there is none to pick from. Ryuzi has no default verbs of its own: the
/// comparator's are random words its fixtures normalize.
const VERB: &str = "Working";

/// The tip row a running Turn shows under its spinner row, the only tip the comparator drew in
/// its recordings; `spinnerTipsOverride.label` does not change its label.
pub(super) const BTW_TIP: &str =
    "  ⎿ \u{a0}Tip: Use /btw to ask a side question without interrupting Ryuzi";

/// How old a Turn must be, when its rows are drawn again, for the tip row to show.
pub(super) const TIP_AFTER: Duration = Duration::from_millis(30_000);

/// What a Turn's spinner shows: its verb, and whether it may show the tip row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) verb: String,
    pub(super) tip: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            verb: VERB.into(),
            tip: true,
        }
    }
}

/// The look of a Turn started in `workspace`, from its settings files and the global state file.
pub(super) fn read(workspace: Option<&Path>) -> Look {
    let btw_uses = profile::state_file()
        .and_then(|file| fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|state| state["btwUseCount"].as_u64())
        .unwrap_or(0);
    look(
        &settings::spinner_settings(workspace),
        btw_uses,
        RandomState::new().hash_one(()),
    )
}

/// The look `settings` set with the /btw command used `btw_uses` times, the verb picked by
/// `seed`. A `replace` list that is not empty is the whole list; otherwise the list is the
/// default verbs, which Ryuzi has none of, followed by the setting's. The tip row shows the /btw
/// tip unless `spinnerTipsEnabled` is false, `spinnerTipsOverride.excludeDefault` is true or
/// /btw was used.
pub(super) fn look(settings: &Map<String, Value>, btw_uses: u64, seed: u64) -> Look {
    let verbs: Vec<&str> = settings
        .get("spinnerVerbs")
        .and_then(|setting| setting["verbs"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let verb = match verbs.len() {
        0 => VERB,
        n => verbs[(seed % n as u64) as usize],
    };
    let enabled = settings.get("spinnerTipsEnabled") != Some(&Value::Bool(false));
    let excluded = settings
        .get("spinnerTipsOverride")
        .is_some_and(|tips| tips["excludeDefault"] == Value::Bool(true));
    Look {
        verb: verb.into(),
        tip: enabled && !excluded && btw_uses == 0,
    }
}

/// The reference picks a tip between Turns. Its history already reflects that pick
/// after the first reply, even when only the /btw hint was visible.
pub(super) fn record_pick(workspace: Option<&Path>) -> std::io::Result<()> {
    use std::sync::OnceLock;

    static START: OnceLock<u64> = OnceLock::new();
    let Some(path) = profile::state_file() else {
        return Ok(());
    };
    let settings = settings::spinner_settings(workspace);
    if settings.get("spinnerTipsEnabled") == Some(&Value::Bool(false)) {
        return Ok(());
    }
    let tips = settings.get("spinnerTipsOverride").unwrap_or(&Value::Null);
    let candidates = candidates(tips);
    profile::update_object(&path, |state| {
        let start = *START.get_or_init(|| {
            let n = state
                .get("numStartups")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            state.insert("numStartups".into(), n.saturating_add(1).into());
            n.saturating_add(1)
        });
        let last = |id: &str| {
            state
                .get("tipsHistory")
                .and_then(|history| history[id].as_u64())
        };
        let selected = candidates
            .iter()
            .rev()
            .filter_map(|tip| {
                if tip.id == "new-user-warmup" && start >= 10 {
                    return None;
                }
                let ago = last(&tip.id).map_or(u64::MAX, |n| start.saturating_sub(n));
                (ago >= tip.cooldown).then_some(((ago, tip.priority), &tip.id))
            })
            .max_by_key(|(rank, _)| *rank);
        let Some((_, id)) = selected else { return };
        if last(id) == Some(start) {
            return;
        }
        let history = state
            .entry("tipsHistory")
            .or_insert_with(|| serde_json::json!({}));
        if !history.is_object() {
            return;
        }
        history[id] = start.into();
        let counts = state
            .entry("tipLifetimeShownCounts")
            .or_insert_with(|| serde_json::json!({}));
        if counts.is_object() {
            counts[id] = counts[id].as_u64().unwrap_or(0).saturating_add(1).into();
        }
    })?;
    Ok(())
}

struct Candidate {
    id: String,
    cooldown: u64,
    priority: i64,
}

fn candidates(tips: &Value) -> Vec<Candidate> {
    let mut entries = Vec::new();
    if tips["excludeDefault"] != true {
        entries.push(Candidate {
            id: "new-user-warmup".into(),
            cooldown: 3,
            priority: 2,
        });
    }
    let mut add = |tip: &Value, fallback: String| {
        let id = if let Some(text) = tip.as_str() {
            if text.trim().is_empty() {
                return;
            }
            fallback
        } else {
            let Some(id) = tip["id"].as_str() else { return };
            if !(1..=64).contains(&id.len())
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                || tip["text"].as_str().is_none_or(|s| s.trim().is_empty())
            {
                return;
            }
            format!("org-tip:{id}")
        };
        if !entries.iter().any(|entry| entry.id == id) {
            entries.push(Candidate {
                id,
                cooldown: tip["cooldownSessions"].as_u64().unwrap_or(0).min(1000),
                priority: tip["priority"].as_i64().unwrap_or(0).clamp(-10, 10),
            });
        }
    };
    if let Some(inline) = tips["tips"].as_array() {
        for (i, tip) in inline.iter().enumerate() {
            add(tip, format!("custom-tip-{i}"));
        }
    }
    if let Some(path) = tips["tipsFile"].as_str() {
        static FILE: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
        let file = FILE.get_or_init(|| read_file(path).unwrap_or_default());
        for (i, tip) in file.iter().enumerate() {
            add(tip, format!("org-tip:file:{i}"));
        }
    }
    entries
}

fn read_file(path: &str) -> Option<Vec<Value>> {
    let path = match path.strip_prefix("~/") {
        Some(rest) => profile::home_dir()?.join(rest),
        None => Path::new(path).to_owned(),
    };
    let name = path.to_string_lossy();
    if !path.is_absolute() || name.starts_with(r"\\") || name.starts_with("//") {
        return None;
    }
    let metadata = path.metadata().ok()?;
    if !metadata.is_file() || metadata.len() > 262144 {
        return None;
    }
    let data: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    data.get("tips").unwrap_or(&data).as_array().cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(text: &str) -> Map<String, Value> {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn the_verb_is_picked_from_the_setting_or_is_working() {
        for (text, verbs) in [
            ("{}", &["Working"][..]),
            (
                r#"{"spinnerVerbs": {"mode": "replace", "verbs": ["Zonking"]}}"#,
                &["Zonking"],
            ),
            (
                r#"{"spinnerVerbs": {"mode": "append", "verbs": ["Zonking"]}}"#,
                &["Zonking"],
            ),
            (
                r#"{"spinnerVerbs": {"mode": "replace", "verbs": []}}"#,
                &["Working"],
            ),
            (
                r#"{"spinnerVerbs": {"mode": "replace", "verbs": ["Zonking", "Fizzing"]}}"#,
                &["Zonking", "Fizzing"],
            ),
        ] {
            let picked: Vec<String> = (0..4)
                .map(|seed| look(&settings(text), 0, seed).verb)
                .collect();
            assert!(
                picked.iter().all(|verb| verbs.contains(&verb.as_str())),
                "{text}: {picked:?}"
            );
            assert!(
                verbs.iter().all(|verb| picked.contains(&verb.to_string())),
                "{text}: {picked:?}"
            );
        }
    }

    #[test]
    fn the_btw_tip_shows_unless_turned_off_excluded_or_used() {
        for (text, uses, tip) in [
            ("{}", 0, true),
            ("{}", 1, false),
            (r#"{"spinnerTipsEnabled": false}"#, 0, false),
            (
                r#"{"spinnerTipsOverride": {"tips": ["A tip"], "label": "Hint"}}"#,
                0,
                true,
            ),
            (
                r#"{"spinnerTipsOverride": {"tips": ["A tip"], "excludeDefault": true}}"#,
                0,
                false,
            ),
        ] {
            assert_eq!(look(&settings(text), uses, 0).tip, tip, "{text} {uses}");
        }
    }
}
