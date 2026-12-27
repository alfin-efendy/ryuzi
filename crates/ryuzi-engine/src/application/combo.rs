//! User-defined Combo settings and Session-local target selection.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Combo {
    pub name: String,
    pub strategy: Strategy,
    pub targets: Vec<Target>,
    /// `continueTurn`: the user's standing consent that a Turn continues on this Combo's next
    /// target after a tool round, carrying the conversation so far. Absent means false.
    pub continue_turn: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target {
    pub provider: String,
    pub model: String,
    /// Stable account ID. Resolve an omitted ID only for keyless access.
    pub account: Option<String>,
    pub weight: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strategy {
    Priority,
    Weighted,
    RoundRobin,
    ResetAware,
    QuotaShare,
    QuotaWeighted,
}

impl Strategy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Priority => "priority",
            Self::Weighted => "weighted",
            Self::RoundRobin => "round-robin",
            Self::ResetAware => "reset-aware",
            Self::QuotaShare => "quota-share",
            Self::QuotaWeighted => "quota-weighted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsError(String);

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SettingsError {}

/// Parse the top-level user settings object. The caller supplies the user settings
/// and resolves Provider, Model and account IDs against its current access.
pub fn parse_combos(settings: &Value) -> Result<BTreeMap<String, Combo>, SettingsError> {
    let settings = settings
        .as_object()
        .ok_or_else(|| SettingsError("User settings must be an object".into()))?;
    let Some(combos) = settings.get("combos") else {
        return Ok(BTreeMap::new());
    };
    combos
        .as_object()
        .ok_or_else(|| SettingsError("combos must be an object".into()))?
        .iter()
        .map(|(name, value)| {
            parse_combo(name, value)
                .map(|combo| (name.clone(), combo))
                .map_err(|error| SettingsError(format!("combos.{name}: {error}")))
        })
        .collect()
}

fn parse_combo(name: &str, value: &Value) -> Result<Combo, String> {
    if name.trim().is_empty() {
        return Err("name must be nonempty".into());
    }
    let fields = value.as_object().ok_or("must be an object")?;
    let strategy = [
        Strategy::Priority,
        Strategy::Weighted,
        Strategy::RoundRobin,
        Strategy::ResetAware,
        Strategy::QuotaShare,
        Strategy::QuotaWeighted,
    ]
    .into_iter()
    .find(|strategy| Some(strategy.as_str()) == fields.get("strategy").and_then(Value::as_str))
    .ok_or("strategy must name one of the six supported strategies")?;
    let continue_turn = match fields.get("continueTurn") {
        None => false,
        Some(value) => value.as_bool().ok_or("continueTurn must be a boolean")?,
    };
    let entries = fields
        .get("targets")
        .and_then(Value::as_array)
        .filter(|targets| !targets.is_empty())
        .ok_or("targets must be a nonempty array")?;

    let mut targets = Vec::with_capacity(entries.len());
    let mut seen = HashSet::new();
    for (index, entry) in entries.iter().enumerate() {
        let target = parse_target(entry).map_err(|error| format!("targets[{index}]: {error}"))?;
        if !seen.insert((target.provider, target.model, target.account)) {
            return Err(format!("targets[{index}]: duplicate target"));
        }
        targets.push(Target {
            provider: target.provider.into(),
            model: target.model.into(),
            account: target.account.map(str::to_owned),
            weight: target.weight,
        });
    }
    Ok(Combo {
        name: name.into(),
        strategy,
        targets,
        continue_turn,
    })
}

struct TargetFields<'a> {
    provider: &'a str,
    model: &'a str,
    account: Option<&'a str>,
    weight: u64,
}

fn parse_target(value: &Value) -> Result<TargetFields<'_>, &'static str> {
    let fields = value.as_object().ok_or("must be an object")?;
    if fields.contains_key("combo") {
        return Err("nested Combos are unsupported");
    }
    let provider = nonempty(fields, "provider").ok_or("provider must be a nonempty string")?;
    let model = nonempty(fields, "model").ok_or("model must be a nonempty string")?;
    if provider == "combo" || model.starts_with("combo::") {
        return Err("nested Combos are unsupported");
    }
    let account = if fields.contains_key("account") {
        Some(nonempty(fields, "account").ok_or("account must be a nonempty string")?)
    } else {
        None
    };
    let weight = match fields.get("weight") {
        Some(value) => value
            .as_u64()
            .filter(|&weight| weight > 0)
            .ok_or("weight must be a positive integer")?,
        None => 1,
    };
    Ok(TargetFields {
        provider,
        model,
        account,
        weight,
    })
}

fn nonempty<'a>(fields: &'a Map<String, Value>, field: &str) -> Option<&'a str> {
    fields
        .get(field)?
        .as_str()
        .filter(|text| !text.trim().is_empty())
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TargetStatus {
    pub quota: Option<QuotaSnapshot>,
    /// Active requests sharing this target's account or keyless destination.
    pub in_flight: usize,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct QuotaSnapshot {
    pub stale: bool,
    /// A Provider-confirmed limit. Use `overall.reset_at` for its expiry.
    pub exhausted: bool,
    pub overall: QuotaWindow,
    pub session: Option<QuotaWindow>,
    pub weekly: Option<QuotaWindow>,
    pub monthly: Option<QuotaWindow>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct QuotaWindow {
    /// A fraction from 0 to 1. An absent or invalid fraction is unknown.
    pub remaining: Option<f64>,
    pub reset_at: Option<SystemTime>,
    /// A quota-share signal to prefer other windows. Zero remaining is exhaustion.
    pub saturated: bool,
}

/// Keep one instance per Session. Each named Combo has its own cursor and deficits.
#[derive(Clone, Default)]
pub struct SelectionState {
    combos: HashMap<String, ComboState>,
}

#[derive(Clone, Default)]
struct ComboState {
    round_robin: usize,
    reset_aware: usize,
    deficits: HashMap<Target, u128>,
}

pub struct Selection<'a> {
    /// Attempt order as indexes into the supplied Combo's targets.
    pub order: Vec<usize>,
    /// The quota strategy used priority because all remaining targets lacked fresh readings.
    pub quota_unknown: bool,
    combo: &'a Combo,
    update: Option<Update>,
}

enum Update {
    RoundRobin(usize),
    ResetAware(usize),
    QuotaShare(Vec<(usize, u128)>),
}

impl SelectionState {
    /// Plan one Turn. The status callback returns `None` for an ineligible target.
    /// The draw callback supplies fractions in [0, 1) for weighted strategies.
    pub fn select<'a>(
        &self,
        combo: &'a Combo,
        now: SystemTime,
        mut status: impl FnMut(&Target) -> Option<TargetStatus>,
        mut draw: impl FnMut() -> f64,
    ) -> Selection<'a> {
        let candidates: Vec<_> = combo
            .targets
            .iter()
            .enumerate()
            .filter_map(|(index, target)| Some((index, status(target)?)))
            .collect();
        let mut selection = Selection {
            order: Vec::new(),
            quota_unknown: false,
            combo,
            update: None,
        };
        let state = self.combos.get(&combo.name);

        match combo.strategy {
            Strategy::Priority => {
                selection.order = candidates.into_iter().map(|(index, _)| index).collect();
            }
            Strategy::Weighted => {
                let weights = candidates
                    .iter()
                    .map(|&(index, _)| (index, combo.targets[index].weight as f64))
                    .collect();
                selection.order = weighted_order(weights, &mut draw);
            }
            Strategy::RoundRobin => {
                selection.order = candidates.into_iter().map(|(index, _)| index).collect();
                if !selection.order.is_empty() {
                    let cursor = state.map_or(0, |state| state.round_robin);
                    let start = cursor % selection.order.len();
                    selection.order.rotate_left(start);
                    selection.update = Some(Update::RoundRobin(cursor.wrapping_add(1)));
                }
            }
            Strategy::ResetAware | Strategy::QuotaShare | Strategy::QuotaWeighted => {
                selection.order_by_quota(candidates, state, now, &mut draw);
            }
        }
        selection
    }

    /// Apply the plan's state once, immediately before the first actual dispatch.
    /// Recheck access and consent and reserve the request slot at dispatch time.
    pub fn record_dispatch(&mut self, selection: &Selection<'_>, target_index: usize) {
        assert!(selection.order.contains(&target_index));
        let Some(update) = &selection.update else {
            return;
        };
        let combo = selection.combo;
        let state = self.combos.entry(combo.name.clone()).or_default();
        match update {
            Update::RoundRobin(cursor) => state.round_robin = *cursor,
            Update::ResetAware(cursor) => state.reset_aware = *cursor,
            Update::QuotaShare(deficits) => {
                state
                    .deficits
                    .retain(|target, _| combo.targets.contains(target));
                for &(index, deficit) in deficits {
                    state.deficits.insert(combo.targets[index].clone(), deficit);
                }
                state.deficits.remove(&combo.targets[target_index]);
            }
        }
    }
}

struct QuotaCandidate {
    index: usize,
    score: f64,
    saturated: bool,
    in_flight: usize,
}

impl Selection<'_> {
    fn order_by_quota(
        &mut self,
        candidates: Vec<(usize, TargetStatus)>,
        state: Option<&ComboState>,
        now: SystemTime,
        draw: &mut impl FnMut() -> f64,
    ) {
        let mut fresh = Vec::new();
        let mut unknown = Vec::new();
        for (index, status) in candidates {
            match status
                .quota
                .map_or(Quota::Unknown, |quota| quota.assess(now))
            {
                Quota::Fresh { score, saturated } => fresh.push(QuotaCandidate {
                    index,
                    score,
                    saturated,
                    in_flight: status.in_flight,
                }),
                Quota::Unknown => unknown.push(index),
                Quota::Exhausted => {}
            }
        }
        if fresh.is_empty() {
            self.quota_unknown = !unknown.is_empty();
            self.order = unknown;
            return;
        }

        self.order = match self.combo.strategy {
            Strategy::ResetAware => {
                fresh.sort_by(|a, b| b.score.total_cmp(&a.score));
                let best = fresh[0].score;
                let tie_count = fresh
                    .iter()
                    .take_while(|target| best - target.score <= 0.05)
                    .count();
                if tie_count > 1 {
                    let cursor = state.map_or(0, |state| state.reset_aware);
                    fresh[..tie_count].rotate_left(cursor % tie_count);
                    self.update = Some(Update::ResetAware(cursor.wrapping_add(1)));
                }
                fresh.into_iter().map(|target| target.index).collect()
            }
            Strategy::QuotaShare => self.quota_share(fresh, state),
            Strategy::QuotaWeighted => {
                let weights = fresh
                    .into_iter()
                    .map(|target| (target.index, target.score / (1.0 + target.in_flight as f64)))
                    .collect();
                weighted_order(weights, draw)
            }
            _ => unreachable!(),
        };
        self.order.extend(unknown);
    }

    fn quota_share(
        &mut self,
        fresh: Vec<QuotaCandidate>,
        state: Option<&ComboState>,
    ) -> Vec<usize> {
        let (mut preferred, mut saturated): (Vec<_>, Vec<_>) =
            fresh.into_iter().partition(|target| !target.saturated);
        if preferred.is_empty() {
            std::mem::swap(&mut preferred, &mut saturated);
        }
        let mut deficits: Vec<_> = preferred
            .into_iter()
            .map(|candidate| {
                let target = &self.combo.targets[candidate.index];
                let previous = state
                    .and_then(|state| state.deficits.get(target))
                    .copied()
                    .unwrap_or(0);
                (
                    candidate,
                    previous.saturating_add(u128::from(target.weight)),
                )
            })
            .collect();
        deficits.sort_by_key(|&(_, deficit)| Reverse(deficit));
        if let [first, second, ..] = &deficits[..] {
            if second.0.in_flight < first.0.in_flight {
                deficits.swap(0, 1);
            }
        }
        let deficits: Vec<_> = deficits
            .into_iter()
            .map(|(candidate, deficit)| (candidate.index, deficit))
            .collect();
        let order = deficits
            .iter()
            .map(|&(index, _)| index)
            .chain(saturated.into_iter().map(|target| target.index))
            .collect();
        self.update = Some(Update::QuotaShare(deficits));
        order
    }
}

fn weighted_order(weights: Vec<(usize, f64)>, draw: &mut impl FnMut() -> f64) -> Vec<usize> {
    let (mut positive, zero): (Vec<_>, Vec<_>) =
        weights.into_iter().partition(|&(_, weight)| weight > 0.0);
    let mut order = Vec::with_capacity(positive.len() + zero.len());
    while positive.len() > 1 {
        let total: f64 = positive.iter().map(|&(_, weight)| weight).sum();
        let mut point = draw().clamp(0.0, 1.0) * total;
        let index = positive
            .iter()
            .position(|&(_, weight)| {
                point -= weight;
                point < 0.0
            })
            .unwrap_or(positive.len() - 1);
        order.push(positive.remove(index).0);
    }
    order.extend(positive.into_iter().chain(zero).map(|(index, _)| index));
    order
}

enum Quota {
    Unknown,
    Exhausted,
    Fresh { score: f64, saturated: bool },
}

impl QuotaSnapshot {
    /// When the last of the windows that are used up resets, as far as a reading told: until then
    /// the account serves nothing.
    pub fn used_up_until(self) -> Option<SystemTime> {
        let windows = [self.session, self.weekly, self.monthly];
        let full = (windows.into_iter().flatten()).filter(|window| window.remaining == Some(0.0));
        let known = full.filter_map(|window| window.reset_at).max();
        known.or(self.overall.reset_at.filter(|_| self.exhausted))
    }

    fn assess(self, now: SystemTime) -> Quota {
        let windows = [Some(self.overall), self.session, self.weekly, self.monthly];
        if (self.exhausted && !self.overall.reset_passed(now))
            || windows
                .into_iter()
                .flatten()
                .any(|window| window.remaining == Some(0.0) && !window.reset_passed(now))
        {
            return Quota::Exhausted;
        }

        let [overall, session, weekly, monthly] =
            windows.map(|window| window.filter(|window| window.remaining != Some(0.0)));
        if self.stale
            || self.exhausted
            || [overall, session, weekly, monthly]
                .into_iter()
                .flatten()
                .all(|window| window.remaining_fraction().is_none())
        {
            return Quota::Unknown;
        }

        // OmniRoute scoreResetAwareQuota with the default weights and exhaustion guard.
        let overall = overall.unwrap_or_default();
        let fallback = overall.remaining_fraction().unwrap_or(0.5);
        let session = session.unwrap_or_default();
        let weekly = weekly.unwrap_or_default();
        let session_remaining = session.remaining_fraction().unwrap_or(fallback);
        let session_score = score_window(session_remaining, session.reset_at, now, 5, 0.45);
        let weekly_score = score_window(
            weekly.remaining_fraction().unwrap_or(fallback),
            weekly.reset_at.or(overall.reset_at),
            now,
            7 * 24,
            0.25,
        );
        let mut score = 0.35 * session_score + 0.65 * weekly_score;
        if let Some(monthly) = monthly {
            let monthly_score = score_window(
                monthly.remaining_fraction().unwrap_or(fallback),
                monthly.reset_at,
                now,
                30 * 24,
                0.25,
            );
            score = 0.75 * score + 0.25 * monthly_score;
        }
        if session_remaining < 0.1 {
            score *= (session_remaining / 0.1).max(0.05);
        }

        let saturated = windows
            .into_iter()
            .flatten()
            .any(|window| window.saturated && !window.reset_passed(now));
        Quota::Fresh { score, saturated }
    }
}

impl QuotaWindow {
    fn reset_passed(self, now: SystemTime) -> bool {
        self.reset_at.is_some_and(|reset| reset <= now)
    }

    fn remaining_fraction(self) -> Option<f64> {
        self.remaining
            .filter(|remaining| (0.0..=1.0).contains(remaining))
    }
}

fn score_window(
    remaining: f64,
    reset_at: Option<SystemTime>,
    now: SystemTime,
    hours: u64,
    remaining_weight: f64,
) -> f64 {
    let urgency = reset_at.map_or(0.5, |reset| {
        let until_reset = reset.duration_since(now).unwrap_or_default();
        (1.0 - until_reset.as_secs_f64() / Duration::from_secs(hours * 3600).as_secs_f64())
            .clamp(0.0, 1.0)
    });
    remaining_weight * remaining + (1.0 - remaining_weight) * urgency * (1.0 - remaining)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::UNIX_EPOCH;

    #[test]
    fn parses_the_six_strategy_names_and_preserves_explicit_targets() {
        let strategies = [
            ("priority", Strategy::Priority),
            ("weighted", Strategy::Weighted),
            ("round-robin", Strategy::RoundRobin),
            ("reset-aware", Strategy::ResetAware),
            ("quota-share", Strategy::QuotaShare),
            ("quota-weighted", Strategy::QuotaWeighted),
        ];
        for (name, strategy) in strategies {
            let settings = json!({
                "combos": {
                    "work": {
                        "strategy": name,
                        "targets": [
                            {"provider":"openai","model":"vendor/example","account":"acct-01"},
                            {"provider":"openai","model":"vendor/example","account":"acct-02","weight":2},
                            {"provider":"opencode-free","model":"free::example"}
                        ]
                    }
                },
                "env": {"unrelated": "setting"}
            });
            let combos = parse_combos(&settings).unwrap();
            let combo = &combos["work"];
            assert_eq!(combo.name, "work");
            assert_eq!(combo.strategy, strategy);
            assert_eq!(strategy.as_str(), name);
            assert_eq!(combo.targets[0].provider, "openai");
            assert_eq!(combo.targets[0].model, "vendor/example");
            assert_eq!(combo.targets[0].account.as_deref(), Some("acct-01"));
            assert_eq!(combo.targets[0].weight, 1);
            assert_eq!(combo.targets[1].account.as_deref(), Some("acct-02"));
            assert_eq!(combo.targets[1].weight, 2);
            assert_eq!(combo.targets[2].account, None);
            assert_eq!(combo.targets[2].model, "free::example");
            assert!(!combos.contains_key("unknown"));
            assert!(!combo.continue_turn);
        }
        assert!(parse_combos(&json!({})).unwrap().is_empty());
    }

    #[test]
    fn continue_turn_is_an_optional_boolean_member() {
        let target = json!([{"provider":"openai","model":"m","account":"acct-01"}]);
        for (value, expected) in [(json!(true), true), (json!(false), false)] {
            let settings = json!({"combos": {"work": {
                "strategy":"priority","targets":target,"continueTurn":value
            }}});
            assert_eq!(
                parse_combos(&settings).unwrap()["work"].continue_turn,
                expected
            );
        }
        for value in [json!("true"), json!(1), Value::Null, json!({})] {
            let settings = json!({"combos": {"work": {
                "strategy":"priority","targets":target,"continueTurn":value
            }}});
            assert_eq!(
                parse_combos(&settings).unwrap_err().to_string(),
                "combos.work: continueTurn must be a boolean"
            );
        }
    }

    #[test]
    fn rejects_invalid_combo_settings() {
        for (settings, error) in [
            (json!([]), "User settings must be an object"),
            (json!({"combos": null}), "combos must be an object"),
            (json!({"combos": {" ": {}}}), "name must be nonempty"),
            (
                json!({"combos": {"work": {"strategy":"random"}}}),
                "strategy must name",
            ),
            (
                json!({"combos": {"work": {"strategy":"priority","targets":[]}}}),
                "nonempty array",
            ),
        ] {
            assert!(parse_combos(&settings)
                .unwrap_err()
                .to_string()
                .contains(error));
        }
    }

    #[test]
    fn rejects_duplicate_nested_and_malformed_targets() {
        let target = json!({"provider":"openai","model":"m","account":"acct-01"});
        let mut duplicate = target.clone();
        duplicate["weight"] = json!(7);
        for (targets, error) in [
            (json!([target, duplicate]), "targets[1]: duplicate target"),
            (
                json!([{"provider":"combo","model":"work"}]),
                "nested Combos",
            ),
            (
                json!([{"provider":"openai","model":"combo::work"}]),
                "nested Combos",
            ),
            (json!([{"combo":"work"}]), "nested Combos"),
            (json!([{"provider":" ","model":"m"}]), "provider must be"),
            (json!([{"provider":"openai","model":null}]), "model must be"),
            (
                json!([{"provider":"openai","model":"m","account":null}]),
                "account must be",
            ),
        ] {
            let settings = json!({"combos": {"work": {"strategy":"priority","targets":targets}}});
            assert!(parse_combos(&settings)
                .unwrap_err()
                .to_string()
                .contains(error));
        }
        for weight in [json!(0), json!(-1), json!(1.5), json!("2"), Value::Null] {
            let settings = json!({"combos": {"work": {"strategy":"priority","targets":[
                {"provider":"openai","model":"m","weight":weight}
            ]}}});
            let error = parse_combos(&settings).unwrap_err().to_string();
            assert!(error.contains("targets[0]: weight must be a positive integer"));
        }
    }

    fn combo(strategy: Strategy) -> Combo {
        Combo {
            name: "work".into(),
            strategy,
            targets: [1, 3, 6, 1, 2, 1]
                .into_iter()
                .enumerate()
                .map(|(index, weight)| Target {
                    provider: "openai".into(),
                    model: "example".into(),
                    account: Some(index.to_string()),
                    weight,
                })
                .collect(),
            continue_turn: false,
        }
    }

    fn status(target: &Target) -> Option<TargetStatus> {
        let index = target.account.as_ref().unwrap().parse::<usize>().unwrap();
        let quota = match index {
            0 => None,
            3 => Some(QuotaSnapshot {
                overall: QuotaWindow {
                    remaining: Some(0.0),
                    reset_at: Some(UNIX_EPOCH + Duration::from_secs(60)),
                    ..Default::default()
                },
                ..Default::default()
            }),
            _ => Some(QuotaSnapshot {
                stale: index == 5,
                overall: QuotaWindow {
                    remaining: Some(0.8),
                    saturated: index == 2,
                    ..Default::default()
                },
                ..Default::default()
            }),
        };
        Some(TargetStatus {
            quota,
            in_flight: if index == 1 { 4 } else { 0 },
        })
    }

    fn no_draw() -> f64 {
        panic!("this strategy does not draw");
    }

    #[test]
    fn priority_keeps_declared_order_and_excludes_ineligible_targets() {
        let combo = combo(Strategy::Priority);
        let selection = SelectionState::default().select(
            &combo,
            UNIX_EPOCH,
            |target| status(target).filter(|_| target.account.as_deref() != Some("1")),
            no_draw,
        );
        assert_eq!(selection.order, [0, 2, 3, 4, 5]);
    }

    #[test]
    fn weighted_draws_without_replacement_and_uses_half_open_intervals() {
        let combo = combo(Strategy::Weighted);
        let mut draws = [0.4, 0.0, 0.8, 0.0, 0.0].into_iter();
        let selection =
            SelectionState::default().select(&combo, UNIX_EPOCH, status, || draws.next().unwrap());
        assert_eq!(selection.order, [2, 0, 4, 1, 3, 5]);
        assert_eq!(draws.next(), None);
        assert_eq!(
            weighted_order(vec![(0, 1.0), (1, 3.0)], &mut || 0.25),
            [1, 0]
        );
    }

    #[test]
    fn round_robin_advances_on_dispatch_and_wraps_per_combo() {
        let combo = combo(Strategy::RoundRobin);
        let mut state = SelectionState::default();
        let order = [0, 1, 2, 3, 4, 5];
        for start in 0..=order.len() {
            let mut expected = order;
            expected.rotate_left(start % order.len());
            // A preview or canceled Turn leaves the cursor in place.
            for _ in 0..2 {
                assert_eq!(
                    state.select(&combo, UNIX_EPOCH, status, no_draw).order,
                    expected
                );
            }
            let selection = state.select(&combo, UNIX_EPOCH, status, no_draw);
            state.record_dispatch(&selection, selection.order[0]);
        }

        let mut other = combo.clone();
        other.name = "personal".into();
        assert_eq!(
            state.select(&other, UNIX_EPOCH, status, no_draw).order,
            order
        );
        assert_eq!(
            SelectionState::default()
                .select(&combo, UNIX_EPOCH, status, no_draw)
                .order,
            order
        );
    }

    #[test]
    fn quota_strategies_skip_the_exhausted_antigravity_claude_group() {
        use crate::adapters::output::{plan, profile::tests::Scratch};

        let root = Scratch::new("combo-antigravity");
        let mut combo = combo(Strategy::ResetAware);
        combo.targets.truncate(2);
        let windows = |used: u32| {
            json!({
                "session": {"used": used, "reset": 4102444800u64},
                "weekly": {"used": used, "reset": 4102531200u64}
            })
        };
        // Both accounts look exhausted at the account level.
        for (target, (claude, gemini)) in combo.targets.iter_mut().zip([(100, 4), (25, 100)]) {
            target.provider = "antigravity".into();
            target.model = "claude-opus-5-5-medium".into();
            let mut row = windows(100);
            row["at"] = json!(SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs());
            row["antigravity"] = json!(true);
            row["exhausted"] = json!(true);
            row["groups"] = json!({
                "Claude and GPT models": windows(claude),
                "Gemini Models": windows(gemini)
            });
            let path = root.0.join(target.account.as_ref().unwrap());
            std::fs::write(path, row.to_string()).unwrap();
        }
        let status = |target: &Target| {
            let path = root.0.join(target.account.as_ref()?);
            Some(TargetStatus {
                quota: plan::read_antigravity_snapshot(&path, &target.model),
                in_flight: 0,
            })
        };
        let state = SelectionState::default();
        for strategy in [
            Strategy::ResetAware,
            Strategy::QuotaShare,
            Strategy::QuotaWeighted,
        ] {
            combo.strategy = strategy;
            assert_eq!(state.select(&combo, UNIX_EPOCH, status, no_draw).order, [1]);
        }
    }

    #[test]
    fn reset_aware_rotates_only_the_leading_tie_band() {
        let combo = combo(Strategy::ResetAware);
        let mut state = SelectionState::default();
        let status = |target: &Target| {
            let mut status = status(target)?;
            if target.account.as_deref() == Some("4") {
                status.quota.as_mut().unwrap().session = Some(QuotaWindow {
                    remaining: Some(0.05),
                    ..Default::default()
                });
            }
            Some(status)
        };
        let first = state.select(&combo, UNIX_EPOCH, status, no_draw);
        assert_eq!(first.order, [1, 2, 4, 0, 5]);
        assert!(!first.quota_unknown);
        state.record_dispatch(&first, 1);
        let second = state.select(&combo, UNIX_EPOCH, status, no_draw);
        assert_eq!(second.order, [2, 1, 4, 0, 5]);
    }

    #[test]
    fn reset_aware_score_includes_reset_pressure_monthly_window_and_exhaustion_guard() {
        let window = |remaining, hours: u64| QuotaWindow {
            remaining: Some(remaining),
            reset_at: Some(UNIX_EPOCH + Duration::from_secs(hours * 3600)),
            ..Default::default()
        };
        let quota = QuotaSnapshot {
            session: Some(window(0.05, 1)),
            weekly: Some(window(0.4, 84)),
            monthly: Some(window(0.8, 720)),
            ..Default::default()
        };
        let Quota::Fresh { score, .. } = quota.assess(UNIX_EPOCH) else {
            panic!("expected fresh quota");
        };
        assert!((score - 0.162034375).abs() < 1e-12);
    }

    #[test]
    fn quota_share_demotes_saturation_and_resets_the_less_busy_winners_deficit() {
        let combo = combo(Strategy::QuotaShare);
        let mut state = SelectionState::default();
        let first = state.select(&combo, UNIX_EPOCH, status, no_draw);
        assert_eq!(first.order, [4, 1, 2, 0, 5]);
        state.record_dispatch(&first, 4);
        let idle = |target: &Target| {
            Some(TargetStatus {
                in_flight: 0,
                ..status(target)?
            })
        };
        let second = state.select(&combo, UNIX_EPOCH, idle, no_draw);
        assert_eq!(second.order, [1, 4, 2, 0, 5]);
        state.record_dispatch(&second, 1);
        let third = state.select(&combo, UNIX_EPOCH, idle, no_draw);
        assert_eq!(third.order, [4, 1, 2, 0, 5]);
    }

    #[test]
    fn quota_weighted_discounts_active_requests_on_each_draw() {
        let combo = combo(Strategy::QuotaWeighted);
        let state = SelectionState::default();
        let mut draws = [0.25, 0.8].into_iter();
        let busy = state.select(&combo, UNIX_EPOCH, status, || draws.next().unwrap());
        assert_eq!(busy.order, [2, 4, 1, 0, 5]);
        let idle = |target: &Target| {
            Some(TargetStatus {
                in_flight: 0,
                ..status(target)?
            })
        };
        let idle = state.select(&combo, UNIX_EPOCH, idle, || 0.25);
        assert_eq!(idle.order, [1, 2, 4, 0, 5]);
    }

    #[test]
    fn quota_strategies_fall_back_for_unknown_readings_but_skip_confirmed_exhaustion() {
        for strategy in [
            Strategy::ResetAware,
            Strategy::QuotaShare,
            Strategy::QuotaWeighted,
        ] {
            let combo = combo(strategy);
            let state = SelectionState::default();
            let unknown = |target: &Target| match target.account.as_deref()? {
                "0" | "3" | "5" => status(target),
                _ => None,
            };
            let before = state.select(&combo, UNIX_EPOCH, unknown, no_draw);
            assert_eq!(before.order, [0, 5]);
            assert!(before.quota_unknown);
            let at_reset = UNIX_EPOCH + Duration::from_secs(60);
            let after = state.select(&combo, at_reset, unknown, no_draw);
            assert_eq!(after.order, [0, 3, 5]);
            assert!(after.quota_unknown);

            let exhausted =
                |target: &Target| status(target).filter(|_| target.account.as_deref() == Some("3"));
            let empty = state.select(&combo, UNIX_EPOCH, exhausted, no_draw);
            assert!(empty.order.is_empty());
            assert!(!empty.quota_unknown);
            let ineligible = state.select(&combo, UNIX_EPOCH, |_| None, no_draw);
            assert!(ineligible.order.is_empty());
            assert!(!ineligible.quota_unknown);
        }
    }

    #[test]
    fn a_confirmed_limit_expires_or_is_replaced_by_a_fresh_reading() {
        let reset_at = UNIX_EPOCH + Duration::from_secs(60);
        let limited = QuotaSnapshot {
            stale: true,
            exhausted: true,
            overall: QuotaWindow {
                reset_at: Some(reset_at),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(matches!(limited.assess(UNIX_EPOCH), Quota::Exhausted));
        assert!(matches!(limited.assess(reset_at), Quota::Unknown));

        let refreshed = QuotaSnapshot {
            overall: QuotaWindow {
                remaining: Some(0.4),
                reset_at: Some(reset_at),
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(matches!(refreshed.assess(UNIX_EPOCH), Quota::Fresh { .. }));
    }

    #[test]
    fn missing_or_invalid_quota_readings_do_not_count_as_zero() {
        for remaining in [None, Some(f64::NAN), Some(-0.5), Some(1.1)] {
            let quota = QuotaSnapshot {
                overall: QuotaWindow {
                    remaining,
                    ..Default::default()
                },
                ..Default::default()
            };
            assert!(matches!(quota.assess(UNIX_EPOCH), Quota::Unknown));
        }
    }
}
