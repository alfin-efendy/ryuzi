//! The price of a Turn's replies. Only the user's global settings can price a Model: the client
//! reads their `modelPricing` table and hands it to the Session as a value. Keys in the table are
//! the Provider ID and exact wire ID joined by "::" (ADRs 0001, 0020, 0034).
use std::fmt;

use serde_json::Value;

use super::combo::Target;
use crate::domain::model::ModelRef;
use crate::domain::turn::{self, TurnError, Usage};

/// What a budget that cannot price a Model refuses with, before anything is sent.
pub const UNPRICED: &str =
    "Cannot enforce --max-budget-usd without verified model pricing. No request was sent.";

/// What a metered Turn refuses an automatic follow-up with, which reports no usage before it is
/// sent (ADR 0039).
pub const UNMETERED_FOLLOW_UP: &str =
    "Cannot enforce --max-budget-usd before an automatic follow-up without usage.";

/// What a WebFetch helper Model without verified pricing is refused with under a budget.
pub const UNPRICED_HELPER: &str =
    "Cannot enforce --max-budget-usd without verified helper Model pricing.";

/// A millionth of a microdollar per unit lets a rate with six decimal places
/// per million tokens be charged without rounding at the budget boundary.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Usd(u128);

impl Usd {
    pub fn budget(value: &str) -> Option<Self> {
        decimal(value, 12).filter(|&n| n > 0).map(Self)
    }
}

impl std::iter::Sum for Usd {
    fn sum<I: Iterator<Item = Usd>>(costs: I) -> Self {
        Usd(costs.fold(0, |total, cost| total.saturating_add(cost.0)))
    }
}

impl fmt::Display for Usd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const SCALE: u128 = 1_000_000_000_000;
        let value = format!("{}.{:012}", self.0 / SCALE, self.0 % SCALE);
        f.write_str(value.trim_end_matches('0').trim_end_matches('.'))
    }
}

/// Reject values outside the supported precision instead of rounding them to zero.
fn decimal(text: &str, places: i32) -> Option<u128> {
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((m, e)) => (m, e.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let mantissa = mantissa.strip_prefix('+').unwrap_or(mantissa);
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let amount = digits.parse::<u128>().ok()?;
    let shift = places
        .checked_add(exponent)?
        .checked_sub(i32::try_from(fraction.len()).ok()?)?;
    let factor = 10u128.checked_pow(shift.unsigned_abs())?;
    if shift < 0 {
        (amount % factor == 0).then_some(amount / factor)
    } else {
        amount.checked_mul(factor)
    }
}

/// What a Session spends: the user's `modelPricing` table, the budget, and the running total of
/// every priced reply.
#[derive(Clone, Default)]
pub struct Spending {
    prices: Value,
    pub limit: Option<Usd>,
    pub total: Usd,
}

/// Checks, before anything is sent, that a `limit` can be enforced with the user's `prices`: every
/// Model the run can answer with is priced, the Combo's `targets` for a Combo (`key_source`
/// `combo`), otherwise the `model` and the `fallback` Model on its Provider.
pub fn check(
    prices: &Value,
    limit: Option<Usd>,
    key_source: &str,
    model: &ModelRef,
    fallback: Option<&str>,
    targets: &[Target],
) -> Result<(), &'static str> {
    if limit.is_none() {
        return Ok(());
    }
    let spending = Spending::new(prices.clone(), limit);
    let priced =
        |provider: &str, model: &str| spending.cost(provider, model, &Usage::default()).is_some();
    let known = if key_source == "combo" {
        !targets.is_empty() && targets.iter().all(|t| priced(&t.provider, &t.model))
    } else {
        priced(&model.provider, &model.id) && fallback.is_none_or(|id| priced(&model.provider, id))
    };
    match known {
        true => Ok(()),
        false => Err(UNPRICED),
    }
}

impl Spending {
    /// Spending priced by the user's `modelPricing` table, `prices`, under `limit`.
    pub fn new(prices: Value, limit: Option<Usd>) -> Self {
        Self {
            prices,
            limit,
            total: Usd::default(),
        }
    }

    pub fn charge(
        &mut self,
        provider: &str,
        model: &str,
        usage: &Usage,
    ) -> Result<Option<Usd>, TurnError> {
        let sum = self
            .cost(provider, model, usage)
            .and_then(|cost| self.total.0.checked_add(cost.0));
        match sum {
            Some(total) => self.total = Usd(total),
            None if self.limit.is_some() => {
                return Err(TurnError::Invalid(
                    "Cannot enforce --max-budget-usd for the reported usage.".into(),
                ))
            }
            None => {}
        }
        Ok(self.limit.filter(|&limit| self.total >= limit))
    }

    pub fn reminder(&self) -> Option<String> {
        let limit = self.limit?;
        let remaining = Usd(limit.0.saturating_sub(self.total.0));
        Some(turn::reminder(&format!(
            "USD budget: ${}/${limit}; ${remaining} remaining",
            self.total
        )))
    }

    pub fn cost(&self, provider: &str, model: &str, usage: &Usage) -> Option<Usd> {
        // Zen only dispatches after checking the listing explicitly says free.
        if provider == "opencode-free" {
            return Some(Usd::default());
        }
        if usage.missing_input || usage.missing_output {
            return None;
        }
        let row = &self.prices[format!("{provider}::{model}")];
        let charge = |key: &str, units: u64, places| {
            let rate = decimal(&row.get(key)?.as_number()?.to_string(), places)?;
            rate.checked_mul(units.into())
        };
        // Both adapters report uncached input. Thinking is already included in output.
        let input = charge("inputUsdPerMillion", usage.input_tokens, 6)?;
        let output = charge("outputUsdPerMillion", usage.output_tokens, 6)?;
        let mut total = input.checked_add(output)?;
        let mut writes = usage.cache_creation_input_tokens;
        for (key, count) in [
            ("cacheWrite1hUsdPerMillion", usage.counted_1h_tokens),
            ("cacheWrite5mUsdPerMillion", usage.counted_5m_tokens),
        ] {
            if row.get(key).is_some() {
                total = total.checked_add(charge(key, count, 6)?)?;
                writes = writes.checked_sub(count)?;
            }
        }
        for (key, units, places) in [
            ("cacheWriteUsdPerMillion", writes, 6),
            ("cacheReadUsdPerMillion", usage.cache_read_input_tokens, 6),
            ("webSearchUsdPerRequest", usage.web_search_requests, 12),
            ("webFetchUsdPerRequest", usage.web_fetch_requests, 12),
        ] {
            if units > 0 || row.get(key).is_some() {
                total = total.checked_add(charge(key, units, places)?)?;
            }
        }
        Some(Usd(total))
    }
}
