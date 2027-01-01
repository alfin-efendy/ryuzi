---
id: f04-provider-access-and-models/26
type: story
title: "modelPricing takes the reference's form from the user's settings"
status: ready-for-agent
blocked_by: [25]
covers: [R42]
areas: [usage/model-pricing]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: modelPricing takes the reference's form from the user's settings

## Outcome

`modelPricing` in the user's settings has the reference's form, with `overrides` and `multiplier`, and prices every spend figure that Ryuzi reports: the cost lines of `/usage`, the status line, the JSON result and the budget. Demo path: set `{"modelPricing": {"multiplier": 0.5, "overrides": {"claude-opus-5-5": {"input": 4, "output": 20, "cacheRead": 0.4, "cacheWrite": 5}}}}`, run `ryuzi -p --output-format json`, and read half the cost of the row.

## Why

Row R42 is partial: Ryuzi has a setting of the same name with a shape of its own, which prices the budget. ADR 0108 decides the form, the keys, the multiplier, the sources and the end of the old rows. Spec: f04-provider-access-and-models R42. The reference honours the setting from managed settings only, so its recording needs a managed source and belongs to 55. Until then this ticket builds from the setting's schema and the arithmetic in the source of 2.1.337 (`chunk-w5hzhzjk.js`, `Eyl`, `Tyl` and `lwr`; `chunk-48dbct1s.js`, `mD`, `xa`, `$ur`, `lD`, `oD` and `lws`). The strings of 2.1.358 hold the same rules.

- A row needs `input`, `output` and `cacheRead`, and `cacheWrite5m` and `cacheWrite1h` or the older `cacheWrite` for whichever of those two is not set. Each is 0 to 10000, in USD per million tokens.
- `longPrompt` needs `abovePromptTokens` and all five rates. It prices a request whether input, cache reads and cache writes together are more than that number.
- `multiplier` is above 0 and at most 10, and scales the whole cost.
- An invalid row or multiplier is told (`Invalid pricing row was ignored`, `"multiplier" must be a number greater than 0 and at most 10. It was ignored.`, `chunk-2bzq81y4.js`), and the rest applies.
- A key that is a Claude Model's own ID also covers the dated forms of that Model. An exact key wins.

## Interfaces

Consumes (exists at this ticket's base):
- The cost lines of the Usage tab, as `tests/fixtures/settings/status-config-and-cost-120x40.json` records them (from 25)
- The one place that prices a Turn, `crates/ryuzi-engine/src/application/pricing.rs`, with the budget that reads it (existing).
Produces (exact, because 55 builds on it):
- The reader of `modelPricing`, which takes the value of one settings source and gives the prices, the multiplier and the problems it found.

## Acceptance criteria

- [ ] AC1 Given a user's `overrides` row, when a Model of that ID answers, then its cost is the sum of each token count and its rate, as the rules above give it, also for a row with `cacheWrite` in place of one or both write rates, and for `longPrompt` at, below and above `abovePromptTokens`. Verify: unit tests in `crates/ryuzi-engine/src/application/pricing.rs` with the counts of a recorded usage object.
- [ ] AC2 Given keys, then a Model ID is compared without regard to case and prices the Model at every Provider, a key `<provider-id>::<model-id>` prices it at that Provider alone and wins over the plain ID, and a Claude Model's ID also prices its dated form unless the dated form has a row of its own. Verify: a unit test with one ID at two Providers and one dated ID.
- [ ] AC3 Given `multiplier`, then it scales the cost of every Model that has a row, its web requests included. A Model without a row stays without a price: its cost is 0 with `costBasis` `unknown`, and a budget that needs it is refused before anything is sent (ADR 0020). OpenCode Free stays free. Verify: a print-mode test for each, with the JSON result.
- [ ] AC4 Given a row without a rate, a rate above 10000, a multiplier of 0 or 11, or an `overrides` that is no object, then the texts above name the key, the bad part is skipped and the other rows apply. Verify: a print-mode test reads stderr, and one at the terminal seam reads the settings problem in the shell.
- [ ] AC5 Given rows in Ryuzi's old form directly under `modelPricing`, then they still price their Model, one notice at start names the new form, and a row in the new form for the same Model wins. Verify: the existing budget tests keep their old rows, with the `costBasis` of AC7, and one new test holds the notice and the order.
- [ ] AC6 Given `webSearch` and `webFetch` in a row, in USD for one request, then a Turn with such a request is priced with them. While the rate is missing, its cost is not known, as today. Verify: a print-mode test with a budget.
- [ ] AC7 Given the same rows, then the cost lines of `/usage`, the cost that the status line's command gets, `total_cost_usd`, `modelUsage.<model>.costUSD` and `--max-budget-usd` show one amount, and a priced Model has `costBasis` `managed`, the reference's word for a configured price, where Ryuzi writes `list` today. Verify: a test at the terminal seam and one at the executable seam with the same replies.
- [ ] AC8 Given `modelPricing` in a project, local or `--settings` file, then it has no effect (ADR 0108). Verify: a print-mode test for each file.
- [ ] AC9 The ledger row of R42 names the new tests as proof, and its gap names only the managed source and the recording (55). Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The executable at AS1 of the root spec for the JSON result, the budget and stderr, and the terminal at AS2 on conhost (ADR 0001), 120x40, for the cost lines and the status line, with the mock Provider that reports the usage.

## Edge cases to pin

- The price labels of `/model` do not change: Ryuzi shows none of its own.
- Ryuzi reads `--settings` as a source once f09-settings-and-policy/03 has landed. Until then a print run with that option ends before a setting counts, and whichever ticket lands second holds the third case of AC8.
- Rates keep their decimal places. A budget is never rounded in the user's favour.
- The release notes of the release that brings the new form name the old one and say that it ends with the next release.

## Scope

Owns: usage/model-pricing.
Touches shared: `crates/ryuzi-engine/src/application/pricing.rs`, `model_pricing` in `crates/ryuzi-engine/src/adapters/output/settings.rs`, and `costBasis` in the JSON result.
Out of scope: managed settings and the recording (55), the budget itself (F05), the removal of the old rows one release later, and a price list that Ryuzi would carry (ADR 0001, ADR 0020).

## Open questions

None.
