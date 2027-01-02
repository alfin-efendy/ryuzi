---
id: f04-provider-access-and-models/25
type: story
title: "/usage shows the recorded cost lines and the Stats tab"
status: ready-for-agent
blocked_by: []
covers: [R41]
areas: [usage/cost-and-stats]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: /usage shows the recorded cost lines and the Stats tab

## Outcome

`/usage`, `/cost` and `/stats` show the Session's cost lines and the Stats tab as recorded. Demo path: start the shell with `--model claude-opus-5-5` and a user `modelPricing` rate for that Model, run one prompt, open `/usage`, and compare the cells with the fixture.

## Why

Row R41 is partial: `tests/fixtures/settings/status-config-and-cost-120x40.json` records the Session rows of the Usage tab (`Estimated cost`, the two durations, the code changes, `Usage by model` and `Prompt cache (main)`) and the empty Stats tab. Ryuzi shows the first rows with the cost `unavailable`, has no `Prompt cache (main)` row, and shows its own text on the Stats tab. The fixture holds the `Prompt cache (main)` row of a reply without cache traffic only, and a real Provider reports cache reads and writes with nearly every reply, so this ticket records that form too. Spec: f04-provider-access-and-models R41.

## Interfaces

Consumes (exists at this ticket's base):
- The Session usage rows of the Usage tab and the Settings panel's tab strip (existing).
- The user's `modelPricing` rows, keyed `provider::model` with USD rates per million tokens, as the budget reads them (existing).
Produces (exact, because another ticket builds on it):
- The cost lines of the Usage tab, as `tests/fixtures/settings/status-config-and-cost-120x40.json` records them
- The cost of a Model comes only from a `modelPricing` row of the user's global settings, as the budget reads it

## Acceptance criteria

- [ ] AC1 Given the user's `modelPricing` row `anthropic::claude-opus-5-5` with 4 and 20 USD per million input and output tokens, and the one-Turn Session of `status-config-and-cost-120x40.json` (case `pn-cost`: `--model claude-opus-5-5`, reply `COST-REPLY-DONE`, 12 input and 5 output tokens), when `/cost` is opened, then the rows `Estimated cost`, `Total duration (API)`, `Total code changes`, `Usage by model` and `Prompt cache (main)` equal the recording, with the cost written `$0.0001` in both places where the recording writes it. The wall duration is an observation and is not compared. Verify: a test at the terminal seam compares the fixture.
- [ ] AC2 Given the Stats tab with no conversation yet, then its rows read `No stats yet` and `Stats appear after your first conversation` as the recording shows them. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given one Turn on an Anthropic Model with a `modelPricing` row and one Turn on an OpenAI Model with none in the same Session, then `Usage by model` holds one row for each Model ID with its own counts, the Anthropic row ends in its cost in parentheses, the OpenAI row ends in `(cost unavailable)`, and `Estimated cost` reads `unavailable`, because the budget also refuses to count a Model it cannot price (`pricing.rs`, `Spending::load`). Verify: a test at the terminal seam with the mock Provider.
- [x] AC4 The behaviour of the reference is recorded: tests/fixtures/settings/usage-prompt-cache-120x40.json holds the `Prompt cache (main)` row with cache writes and reads, with writes only, after a lost cache and with a second Model, from 2.1.358. Verify: the fixture exists and names the build, and `make docs-check` accepts it.
- [ ] AC5 Given those Sessions, then the rows `Prompt cache (main)` and `Usage by model` equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC6 The ledger row of R41 names the new tests as proof, and its only gaps are the Stats tab with data (50) and the plan usage of R52. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The terminal at AS2 of the root spec: keys and paste into a pseudo console on conhost (ADR 0001), observed through the terminal cells, the cursor and the profile's files, with the mock Provider recording what is sent. The panel is compared with no subscription account signed in, where ADR 0060 leaves it unchanged.

## Edge cases to pin

- A cost above 0.5 USD: the reference writes two decimals above 0.5 and four below (chunk-k1v8mcjf.js, function `V6`).
- A Session with no reply yet reads `Estimated cost:         $0.0000` and `Usage:                 0 input, 0 output, 0 cache read, 0 cache write`, with no `Usage by model` and no `Prompt cache (main)` row (case `no-turn`). It replaces Ryuzi's `usage and cost unavailable` row.
- A cost of exactly 0.5 reads `$0.5000`, and 0.504 reads `$0.50` (cases `cost-exactly-half`, `cost-just-above-half`). Token counts read `999`, `1.0k`, `45.7k` and `1.2m` (case `large-counts`).
- The reference takes `modelPricing` from managed settings only and ignores the user's row (case `one-turn-multiplier-only`). Its recorded costs are its own rates for `claude-opus-5-5`: 4 input, 20 output, 0.2 cache read and 5 cache write. A test of AC5 puts these rates in Ryuzi's row.
- The end of `Prompt cache (main)` takes three forms: `no prompt caching reported by the API`, `warm (5m TTL, last activity 5s ago)` and `cold — idle 7s, next turn re-caches ~12 tokens` (cases `write-then-read`, `second-model`). After a lost cache the middle reads `1 miss (last 5s ago — likely cause: prompt unchanged — likely server-side, 21.0k tokens re-cached)` (case `read-then-lost`). The seconds are observations.
- The percentage is the cache reads over all input tokens of the requests. With two Models the row counts the requests of both, and `Usage by model` lists them in the order of first use (case `second-model`).

## Scope

Owns: usage/cost-and-stats.
Touches shared: `apps/cli/src/adapters/input/tui/tests/status.rs` (new cases), and the pricing reader `crates/ryuzi-engine/src/application/pricing.rs` (moved out of print mode by engine-session-and-turn/40), which the Usage tab reads in place of the budget alone.
Out of scope: the subscription quota (R52, 28), the other tabs of the Settings panel (F09), the Stats tab once there are conversations (50), and any price Ryuzi would carry itself: Ryuzi has no built-in price list and invents no price for a Model it does not know (ADR 0001, ADR 0020), so the reference's own price for a Model is not copied.

## Hints (may be stale)

The Session rows are built in `apps/cli/src/adapters/input/tui/conversation/usage.rs` (`SessionUsage::rows`), and the Stats tab text is in `apps/cli/src/adapters/input/tui/status.rs`.

## Open questions

None.
