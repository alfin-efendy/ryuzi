//! The spinner row's verb and the tip row under it, as the settings `spinnerVerbs`,
//! `spinnerTipsEnabled` and `spinnerTipsOverride` and the global state file's `btwUseCount` set
//! them (fixtures/terminal/spinner-settings-120x40.json, turn-spinner-row-120x40.json).
//!
//! A tip is picked when a Turn ends and drawn by the Turns after it; the global state file keeps
//! when each tip was last picked (chunk-7efwbsvy.js `_pickNewSpinnerTip`, chunk-csxjt2jn.js `WJ`
//! and `JBt`, chunk-mqqrx2q5.js `CHr`).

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

/// The label of the /btw tip and of a tip without a label of its own.
const LABEL: &str = "Tip";

/// The /btw tip, the only default tip the comparator drew in its recordings.
const BTW: &str = "Use /btw to ask a side question without interrupting Ryuzi";

/// How old a Turn must be, when its rows are drawn again, for the /btw tip to show.
pub(super) const TIP_AFTER: Duration = Duration::from_millis(30_000);

/// The default tip that a fresh profile's pick finds among the comparator's own tips; Ryuzi
/// draws none of those (chunk-ddj4da5a.js: priority 2, cool-down 3, below 10 startups).
const WARMUP: &str = "new-user-warmup";

/// What a Turn's spinner shows: its verb, whether it may show the /btw tip and whether only a
/// custom tip may show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Look {
    pub(super) verb: String,
    /// `spinnerTipsEnabled` is not false and /btw was never used.
    pub(super) btw: bool,
    /// `spinnerTipsOverride` excludes the default tips (settings::SpinnerTips::exclusive).
    pub(super) exclusive: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            verb: VERB.into(),
            btw: true,
            exclusive: false,
        }
    }
}

/// A tip picked when a Turn ended, which the next Turns draw with its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tip {
    pub(super) label: String,
    pub(super) text: String,
}

/// The tip row: `  ⎿ `, a no-break space, the label, `: ` and the tip.
fn row(label: &str, text: &str) -> String {
    format!("  ⎿ \u{a0}{label}: {text}")
}

/// The tip row of a Turn that was `age` old when its rows were last drawn, with `picked` the tip
/// picked when the last Turn ended. Only the picked tip shows while the default tips are
/// excluded; otherwise the /btw tip once the Turn is older than [`TIP_AFTER`], and the picked
/// tip before (chunk-7efwbsvy.js, `TXt`).
pub(super) fn tip_row(look: &Look, picked: Option<&Tip>, age: Duration) -> Option<String> {
    if !look.exclusive && look.btw && age > TIP_AFTER {
        return Some(row(LABEL, BTW));
    }
    picked.map(|tip| row(&tip.label, &tip.text))
}

/// The look of a Turn started in `workspace`, from its settings files and the global state file.
pub(super) fn read(workspace: Option<&Path>) -> Look {
    let btw_uses = profile::state_file()
        .and_then(|file| fs::read(file).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|state| state["btwUseCount"].as_u64())
        .unwrap_or(0);
    let mut look = look(
        &settings::spinner_settings(workspace),
        btw_uses,
        RandomState::new().hash_one(()),
    );
    look.exclusive = settings::spinner_tips(workspace).exclusive;
    look
}

/// The look `settings` set with the /btw command used `btw_uses` times, the verb picked by
/// `seed`. A `replace` list that is not empty is the whole list; otherwise the list is the
/// default verbs, which Ryuzi has none of, followed by the setting's. The /btw tip may show
/// unless `spinnerTipsEnabled` is false or /btw was used.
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
    Look {
        verb: verb.into(),
        btw: enabled(settings) && btw_uses == 0,
        exclusive: false,
    }
}

fn enabled(settings: &Map<String, Value>) -> bool {
    settings.get("spinnerTipsEnabled") != Some(&Value::Bool(false))
}

/// Picks the tip the Turns after a Turn that ended in `workspace` show, and records it in the
/// global state file as shown at this startup. None when tips are turned off or the pick is one
/// of the comparator's default tips, which Ryuzi does not draw.
pub(super) fn pick(workspace: Option<&Path>) -> std::io::Result<Option<Tip>> {
    use std::sync::OnceLock;

    /// This process's startup number, counted on its first pick.
    static START: OnceLock<u64> = OnceLock::new();
    let Some(path) = profile::state_file() else {
        return Ok(None);
    };
    if !enabled(&settings::spinner_settings(workspace)) {
        return Ok(None);
    }
    let tips = settings::spinner_tips(workspace);
    let mut picked = None;
    profile::update_object(&path, |state| {
        let start = *START.get_or_init(|| {
            let n = state
                .get("numStartups")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .saturating_add(1);
            state.insert("numStartups".into(), n.into());
            n
        });
        let shown = |id: &str| {
            state
                .get("tipsHistory")
                .and_then(|history| history[id].as_u64())
        };
        let Some(choice) = choose(&tips, start, shown) else {
            return;
        };
        picked = choice.tip.map(|tip| Tip {
            label: tip.label.clone(),
            text: tip.text.clone(),
        });
        record(state, choice.id, start);
    })?;
    Ok(picked)
}

/// A tip that may be picked.
#[derive(Debug)]
struct Candidate<'a> {
    id: &'a str,
    cooldown: u64,
    priority: i64,
    /// The custom tip, or none for a default tip.
    tip: Option<&'a settings::CustomTip>,
}

/// The tip picked at startup number `start`, where `shown` gives the startup a tip was last
/// shown at. The custom tips alone while they exclude the default tips, else the default tip
/// and then the custom tips; those whose cool-down has passed; of them the one shown the most
/// startups ago, an unseen one counting as the oldest, then the one of the highest priority,
/// then the first (chunk-ddj4da5a.js `Ti`, chunk-7efwbsvy.js `$X`, chunk-csxjt2jn.js `WJ`).
fn choose<'a>(
    tips: &'a settings::SpinnerTips,
    start: u64,
    shown: impl Fn(&str) -> Option<u64>,
) -> Option<Candidate<'a>> {
    let mut candidates = Vec::new();
    if !(tips.trusted > 0 && tips.exclusive) && start < 10 {
        candidates.push(Candidate {
            id: WARMUP,
            cooldown: 3,
            priority: 2,
            tip: None,
        });
    }
    candidates.extend(tips.tips.iter().map(|tip| Candidate {
        id: &tip.id,
        cooldown: tip.cooldown,
        priority: tip.priority,
        tip: Some(tip),
    }));
    let ago = |id: &str| match shown(id) {
        None | Some(0) => u64::MAX,
        Some(at) => start.saturating_sub(at),
    };
    candidates
        .into_iter()
        .filter(|candidate| ago(candidate.id) >= candidate.cooldown)
        .fold(None, |best: Option<Candidate>, candidate| match &best {
            Some(best_one)
                if (ago(best_one.id), best_one.priority)
                    >= (ago(candidate.id), candidate.priority) =>
            {
                best
            }
            _ => Some(candidate),
        })
}

/// Records tip `id` as shown at startup `start`: its startup in `tipsHistory` and one more
/// showing in `tipLifetimeShownCounts`, unless it was already shown at this startup
/// (chunk-csxjt2jn.js, `JBt`).
fn record(state: &mut Map<String, Value>, id: &str, start: u64) {
    if state
        .get("tipsHistory")
        .is_some_and(|history| history[id].as_u64() == Some(start))
    {
        return;
    }
    let history = state
        .entry("tipsHistory")
        .or_insert_with(|| Value::Object(Map::new()));
    if !history.is_object() {
        return;
    }
    history[id] = start.into();
    let counts = state
        .entry("tipLifetimeShownCounts")
        .or_insert_with(|| Value::Object(Map::new()));
    if counts.is_object() {
        counts[id] = counts[id].as_u64().unwrap_or(0).saturating_add(1).into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use settings::{CustomTip, SpinnerTips};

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
    fn the_btw_tip_may_show_unless_turned_off_or_used() {
        for (text, uses, btw) in [
            ("{}", 0, true),
            ("{}", 1, false),
            (r#"{"spinnerTipsEnabled": false}"#, 0, false),
        ] {
            assert_eq!(look(&settings(text), uses, 0).btw, btw, "{text} {uses}");
        }
    }

    /// chunk-7efwbsvy.js, `TXt`: with the default tips excluded only the picked tip shows, from
    /// the Turn's start; otherwise the /btw tip replaces it past 30 s.
    #[test]
    fn the_tip_row_shows_the_picked_tip_or_the_btw_tip() {
        let picked = Tip {
            label: "Hint".into(),
            text: "A tip".into(),
        };
        let custom = Some("  ⎿ \u{a0}Hint: A tip".to_owned());
        let btw = Some(
            "  ⎿ \u{a0}Tip: Use /btw to ask a side question without interrupting Ryuzi".to_owned(),
        );
        let early = Duration::from_secs(1);
        let late = Duration::from_millis(30_001);
        let exclusive = Look {
            exclusive: true,
            ..Look::default()
        };
        let used = Look {
            btw: false,
            ..Look::default()
        };
        for (look, picked, age, row) in [
            (&exclusive, Some(&picked), early, &custom),
            (&exclusive, Some(&picked), late, &custom),
            (&exclusive, None, late, &None),
            (&Look::default(), Some(&picked), early, &custom),
            (&Look::default(), Some(&picked), late, &btw),
            (&Look::default(), None, early, &None),
            (&Look::default(), None, late, &btw),
            (&Look::default(), None, TIP_AFTER, &None),
            (&used, Some(&picked), late, &custom),
            (&used, None, late, &None),
        ] {
            assert_eq!(
                &tip_row(look, picked, age),
                row,
                "{look:?} {picked:?} {age:?}"
            );
        }
    }

    fn tip(id: &str, cooldown: u64, priority: i64) -> CustomTip {
        CustomTip {
            id: id.into(),
            text: format!("{id} text"),
            label: "Hint".into(),
            cooldown,
            priority,
        }
    }

    fn chosen(tips: &SpinnerTips, start: u64, history: &[(&str, u64)]) -> Option<String> {
        choose(tips, start, |id| {
            history
                .iter()
                .find(|(seen, _)| *seen == id)
                .map(|(_, at)| *at)
        })
        .map(|candidate| candidate.id.to_owned())
    }

    /// The tip shown the most startups ago wins, an unseen one counting as the oldest; then the
    /// higher priority; then the first. A tip shown fewer startups ago than its cool-down is not
    /// picked (fixture spinner-settings-120x40.json, two-priority: after the first Turn the
    /// higher priority tip, after the second the other, unseen one).
    #[test]
    fn the_pick_is_the_oldest_then_the_highest_priority() {
        let both = SpinnerTips {
            tips: vec![tip("org-tip:low", 0, 1), tip("org-tip:high", 0, 5)],
            trusted: 2,
            exclusive: true,
        };
        assert_eq!(chosen(&both, 1, &[]).as_deref(), Some("org-tip:high"));
        assert_eq!(
            chosen(&both, 1, &[("org-tip:high", 1)]).as_deref(),
            Some("org-tip:low")
        );
        assert_eq!(
            chosen(&both, 3, &[("org-tip:high", 1), ("org-tip:low", 2)]).as_deref(),
            Some("org-tip:high")
        );
        assert_eq!(
            chosen(&both, 2, &[("org-tip:high", 1), ("org-tip:low", 1)]).as_deref(),
            Some("org-tip:high")
        );
        let same = SpinnerTips {
            tips: vec![tip("custom-tip-0", 0, 0), tip("custom-tip-1", 0, 0)],
            trusted: 2,
            exclusive: true,
        };
        assert_eq!(chosen(&same, 1, &[]).as_deref(), Some("custom-tip-0"));
        let cooling = SpinnerTips {
            tips: vec![tip("org-tip:cool", 1, 0)],
            trusted: 1,
            exclusive: true,
        };
        assert_eq!(chosen(&cooling, 1, &[("org-tip:cool", 1)]), None);
        assert_eq!(
            chosen(&cooling, 2, &[("org-tip:cool", 1)]).as_deref(),
            Some("org-tip:cool")
        );
        assert_eq!(
            chosen(&cooling, 2, &[("org-tip:cool", 0)]).as_deref(),
            Some("org-tip:cool")
        );
    }

    /// Without the default tips excluded the comparator's own warm-up tip takes part: it wins
    /// over a custom tip of lower priority (spinner-settings-120x40.json, tips-string records
    /// `new-user-warmup`, tips-object its priority-10 tip) and is gone from the tenth startup.
    #[test]
    fn the_warm_up_tip_takes_part_unless_the_default_tips_are_excluded() {
        let string = SpinnerTips {
            tips: vec![tip("custom-tip-0", 0, 0)],
            trusted: 1,
            exclusive: false,
        };
        assert_eq!(chosen(&string, 1, &[]).as_deref(), Some(WARMUP));
        assert_eq!(chosen(&string, 10, &[]).as_deref(), Some("custom-tip-0"));
        assert_eq!(
            chosen(&string, 2, &[(WARMUP, 1)]).as_deref(),
            Some("custom-tip-0")
        );
        let object = SpinnerTips {
            tips: vec![tip("org-tip:probe-tip", 0, 10)],
            ..string.clone()
        };
        assert_eq!(
            chosen(&object, 1, &[]).as_deref(),
            Some("org-tip:probe-tip")
        );
        let exclusive = SpinnerTips {
            exclusive: true,
            ..string.clone()
        };
        assert_eq!(chosen(&exclusive, 1, &[]).as_deref(), Some("custom-tip-0"));
        assert_eq!(
            chosen(&SpinnerTips::default(), 1, &[]).as_deref(),
            Some(WARMUP)
        );
    }

    /// A tip shown again at the same startup changes nothing; at a later one it moves to that
    /// startup and counts one more showing.
    #[test]
    fn a_pick_is_recorded_once_per_startup() {
        let mut state = Map::new();
        record(&mut state, "org-tip:a", 1);
        record(&mut state, "org-tip:a", 1);
        record(&mut state, "org-tip:b", 1);
        record(&mut state, "org-tip:a", 2);
        assert_eq!(
            Value::Object(state),
            serde_json::json!({
                "tipsHistory": {"org-tip:a": 2, "org-tip:b": 1},
                "tipLifetimeShownCounts": {"org-tip:a": 2, "org-tip:b": 1},
            })
        );
    }
}
