# 0108. Take the reference's form of model pricing, from the user's settings too

- Status: accepted
- Date: 2027-01-01
- Decided by: the owner for the form, the old rows, the multiplier and the sources; the qualified key, the two request rates and the notice are the agent's call
- Kind: parity in the form; deliberate difference in the sources, in a key that names a Provider, and in what an unpriced Model costs
- Deviates from reference: yes: the user's own settings can price a Model, a key can name the Provider, and a Model without a row has no price instead of the vendor's list price
- Spec: f04-provider-access-and-models/R42
- Amends: 0020
- Amended by: none
- Superseded by: none

## Context

Ryuzi and the reference both have a setting `modelPricing`, with different shapes.

- **Ryuzi's** is read from the user's settings file only. Its rows are keyed `<provider-id>::<model-id>` and hold fields such as `inputUsdPerMillion`. It decides whether `--max-budget-usd` can be enforced. Ryuzi carries no prices of its own (ADR 0020), so a Model without a row has no price.
- **The reference's** has two members. `overrides` maps a Model ID to USD rates per million tokens. `multiplier`, above 0 and up to 10, scales every computed cost, also that of an overridden Model. It is honoured from managed settings only, or from a host application that manages the provider, and ignored in user, project, local and `--settings` sources. A Model without a row costs the vendor's list price.

An organization that writes `modelPricing` for the reference should be able to hand the same block to Ryuzi. Ryuzi cannot take over the reference's sources: with no prices of its own, a user on a computer without managed settings could then never set a budget.

## Decision

**The form is the reference's.** `modelPricing` holds `multiplier` and `overrides`. A row has `input`, `output`, `cacheRead`, `cacheWrite5m` and `cacheWrite1h`, each 0 to 10000. The older `cacheWrite` is the price for whichever of the two write rates is not set. `longPrompt`, with `abovePromptTokens` and its own five rates, prices a prompt above that length. A bad row or a bad multiplier is reported and skipped, and the rest applies.

**The key.** A key is a Model ID, compared without regard to case, and prices that Model at every Provider. A key `<provider-id>::<model-id>` prices it at one Provider and wins over the plain ID. Ryuzi needs the second form because the same ID can cost different amounts at two Providers.

**The multiplier scales every Model that has a row.** A Model without a row stays unpriced: there is nothing to scale.

**What an unpriced Model means** stays as ADR 0020 has it: its cost is 0 with `costBasis` `"unknown"`, and a budget that it would need is refused before anything is sent. A priced one has the `costBasis` that the recording shows for a configured price. OpenCode Free stays free.

**Two rates are Ryuzi's own.** A row can hold `webSearch` and `webFetch`, in USD for one request. The reference has a built-in price for a web search and Ryuzi has none, so a budget needs them. A Turn that made such a request has no known cost while the rate is missing, as today.

**The sources.** The user's settings file and managed settings. When managed settings hold `modelPricing`, theirs is used whole and the user's is ignored, so that an organization's rates are not mixed with others. Project, local and `--settings` sources are ignored, because a repository must not decide what a budget counts.

**The old rows.** Rows in Ryuzi's earlier form, which stand directly under `modelPricing`, are read for one more release, with one notice at start that names the new form. A row in the new form for the same Model wins. The release after that reports them as unknown and skips them.

## Options not chosen

- **Report the multiplier and skip it.** This was the owner's first answer, to a question that said wrongly that the multiplier scales only the vendor's list prices. He changed it on the same day.
- **Managed settings only, as the reference.** Nobody without managed settings could use `--max-budget-usd`.
- **Carry Anthropic's list prices.** Prices change without a release of Ryuzi, and a wrong price makes a budget wrong without a sign of it (ADR 0020).
- **Keep Ryuzi's form beside the reference's for good.** Two forms under one key would have to be explained and tested for no gain.

## Consequences

- f04-provider-access-and-models/26 builds this. The reference's cases are recorded in the container of ADR 0078, because its other sources are ignored.
- The part about managed settings works once f09-settings-and-policy/26 reads them.
- `--max-budget-usd`, the cost lines of `/usage`, the status line, `total_cost_usd` and `modelUsage` all take the price from one place, `crates/ryuzi-engine/src/application/pricing.rs`.
- The release notes of the release that brings the new form name the old one and its end.

## Evidence

- The setting's schema and description: `chunk-w5hzhzjk.js` (`Eyl`, `Tyl`, `lwr`) in 2.1.337. The strings of 2.1.358 hold the same sentences on the multiplier and the sources, read on 2027-01-01.
- The sources and the arithmetic: `chunk-48dbct1s.js` (`si`, `mD`, `$ur`) in 2.1.337.
- Ryuzi's form today: `crates/ryuzi-engine/src/application/pricing.rs` and `apps/cli/tests/print.rs`.
- The owner's answers, 2027-01-01.
