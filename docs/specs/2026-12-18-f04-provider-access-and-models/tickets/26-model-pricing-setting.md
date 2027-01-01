---
id: f04-provider-access-and-models/26
type: story
title: "modelPricing prices the reported spend at contracted rates"
status: draft
blocked_by: [25]
covers: [R42]
areas: [usage/model-pricing]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: modelPricing prices the reported spend at contracted rates

## Outcome

`modelPricing` prices the cost lines of `/usage` and the budget at contracted rates. Demo path: set `modelPricing` in the user's settings and compare the cost lines.

## Why

Row R42 is partial: nothing records the reference's `modelPricing`, and Ryuzi already has a setting of the same name with a different shape that prices the budget only. Spec: f04-provider-access-and-models R42.

## Interfaces

Consumes (exists at this ticket's base):
- The cost lines of the Usage tab, as `tests/fixtures/settings/status-config-and-cost-120x40.json` records them (from 25)
Produces (exact, because no other ticket builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `modelPricing` with a multiplier and with an override is recorded as a fixture beside the existing ones: the `Estimated cost` and `Usage by model` rows of `/cost`, and `total_cost_usd` and `modelUsage.<model>.costUSD` of the JSON result. The reference's schema is `multiplier` (a number above 0 and up to 10) and `overrides` (a map from a Model ID to USD rates per million tokens, each 0 to 10000: `input`, `output`, `cacheRead`, `cacheWrite5m` and `cacheWrite1h`), and it affects `/cost`, the status line, `total_cost_usd`, `--max-budget-usd` and the cost metric, but not the price labels of `/model` (chunk-w5hzhzjk.js). The recorded overrides also hold a row with the older `cacheWrite` in place of one or both write rates; a `longPrompt` with `abovePromptTokens` and its own five rates, with a prompt on each side of it; a row that lacks a rate, which is reported and skipped while the others apply; and a row keyed by a known Model's ID for a request to its dated form. The recording goes through the comparator probe harness: print mode and a terminal at 120x40, a scripted mock Provider on loopback, an API key that is not real, no sign-in and nothing read from the user's home. The raw capture stays outside the repository and the fixture names its evidence ID. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given the recording, when `modelPricing` is set in the form that the answer to the open question below fixes, then the cost lines and the JSON result's costs equal the recording. Verify: a test at the terminal seam and one at the executable seam compare the fixture.
- [ ] AC3 The ledger row of R42 names the new tests as proof and has no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The JSON result is observed at AS1.

## Scope

Owns: usage/model-pricing.
Touches shared: the pricing reader `crates/ryuzi-engine/src/application/pricing.rs` (moved out of print mode by engine-session-and-turn/40), which the budget and (after 25) the Usage tab read.
Out of scope: the budget itself (F05), and a price list that Ryuzi would carry (ADR 0001, ADR 0020).

## Hints (may be stale)

Ryuzi's existing `modelPricing` is read only from the user's global settings, with rows keyed `provider::model` and fields such as `inputUsdPerMillion` (`pricing.rs`, tests in `apps/cli/tests/print.rs`). The reference's setting has the different shape that AC1 names (chunk-w5hzhzjk.js).

## Open questions

- The reference's `multiplier` scales the vendor's list prices, and Ryuzi has no list prices (ADR 0020). The reference's `overrides` and Ryuzi's existing rows both name the key `modelPricing` with different shapes. Which form does `modelPricing` take in Ryuzi, and what does `multiplier` scale? This needs an ADR, so the ticket waits for the owner's answer.
