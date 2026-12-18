//! Only the user's global settings can price a Model. Keys in modelPricing are
//! the Provider ID and exact wire ID joined by "::" (ADRs 0001, 0020, 0034).
use std::{fmt, fs};

use super::{cli::TurnOptions, Configured, TurnError, Usage};
use crate::adapters::output::settings;
use crate::application::tools::Effects;
use serde_json::Value;

/// A millionth of a microdollar per unit lets a rate with six decimal places
/// per million tokens be charged without rounding at the budget boundary.
#[derive(Clone, Copy, Default, PartialEq, PartialOrd)]
pub struct Usd(u128);

impl Usd {
    pub fn budget(value: &str) -> Option<Self> {
        decimal(value, 12).filter(|&n| n > 0).map(Self)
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

pub(super) struct Spending {
    prices: Value,
    pub limit: Option<Usd>,
    pub total: Usd,
}

impl Spending {
    pub fn load<P, E: Effects>(
        options: &TurnOptions,
        run: Option<&Configured<P, E>>,
    ) -> Result<Self, &'static str> {
        let prices = settings::user_settings_file()
            .and_then(|file| fs::read(file).ok())
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .and_then(|mut user| user.get_mut("modelPricing").map(Value::take))
            .unwrap_or_default();
        let spending = Self {
            prices,
            limit: options.max_budget,
            total: Usd::default(),
        };
        if let Some(run) = run.filter(|_| spending.limit.is_some()) {
            let priced = |provider: &str, model: &str| {
                spending.cost(provider, model, &Usage::default()).is_some()
            };
            let known = if run.key_source == "combo" {
                !options.combo_targets.is_empty()
                    && options
                        .combo_targets
                        .iter()
                        .all(|t| priced(&t.provider, &t.model))
            } else {
                priced(&run.model.provider, &run.model.id)
                    && run
                        .fallback
                        .as_deref()
                        .is_none_or(|id| priced(&run.model.provider, id))
            };
            if !known {
                return Err("Cannot enforce --max-budget-usd without verified model pricing. No request was sent.");
            }
        }
        Ok(spending)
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
        Some(crate::domain::turn::reminder(&format!(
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
