---
id: f04-provider-access-and-models/45
type: story
title: "Show three Go usage windows for a personal key"
status: ready-for-agent
blocked_by: [32]
covers: [R62]
areas: [access/go-usage-key]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 45: Show three Go usage windows for a personal key

## Outcome

Demo path: Compare `/usage` with `ryuzi usage opencode-go --account LABEL` for a saved personal key.

## Why

Existing subscription views skip API keys, and a Go key has three meters. The signed-in account's meters are ticket 42, split on 2026-12-20 so this part runs beside the account work. Spec: f04-provider-access-and-models R62 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The shared AccountUsage renderer, revision cache and CLI filters (existing).
- `opencode-go personal key account` (from 32)
Produces (exact):
- `three Go usage windows for a personal key in the Usage tab, text and JSON` as specified in R62.

## Acceptance criteria

- [ ] AC1 A personal key uses `GET https://opencode.ai/inference/go/v1/usage` with Bearer alone. Verify: record one request per selected key account with JSON Accept, no history, no endpoint probing and no request for unrelated API keys.
- [ ] AC2 Render rolling (5 hours), weekly and monthly in order using R62 names, percentages and reset dates. Show `Limit reached.` for each rate-limited window even below 100%. Verify: compare both text surfaces for zero, fractional usage and two simultaneous limits, with no redemption controls.
- [ ] AC3 Keep the existing JSON fields and precision, including `active`, used and remaining percentages and UTC reset. Verify: compare filtered JSON with the fixture and check that stale or expired windows and secrets are absent.
- [ ] AC4 Saved readings appear while the tab refreshes off the drawing thread. Failed or malformed reads give revision-scoped stale data or unavailable. A 401 or 403 for the key clears its reading. Verify: delay the reply, switch accounts, remove the key and test malformed dates and percentages outside 0–100.
- [ ] AC5 The R62 ledger row names the key proof and leaves the signed-in account to 42. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS1 and AS2 with AS3 loopback meters and fixed time. No live quota or reset operation.

## Scope

Owns: access/go-usage-key.
Touches shared: account enumeration, plan cache and Usage renderer.
Out of scope: the signed-in account (42), reset credits, budgets and changes to other Providers.

## Hints (may be stale)

`apps/cli/src/adapters/input/accounts.rs`, `crates/ryuzi-engine/src/adapters/output/plan/usage.rs`. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/usage-limits.ts:35–52,98–103,148–187`, `app/src/usage/limits.ts:128–149`, `services/site/src/docs/content/console/go.mdx:286–322`.

## Open questions

None.
