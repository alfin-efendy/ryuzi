---
id: f04-provider-access-and-models/42
type: story
title: "Show three Go usage windows for a signed-in account"
status: ready-for-agent
blocked_by: [41, 45]
covers: [R62]
areas: [access/go-usage]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: Show three Go usage windows for a signed-in account

## Outcome

Demo path: Compare `/usage` with `ryuzi usage opencode-go --account LABEL` for a signed-in account beside a key.

## Why

Ticket 45 shows the meters for a personal key (split on 2026-12-20). A signed-in account needs the renewed token, its organization and the signed-out stop. Spec: f04-provider-access-and-models R62 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The shared AccountUsage renderer, revision cache and CLI filters (existing).
- `Go account resolution that stops on OpencodeConsole.SignedOut` (from 41)
- `three Go usage windows for a personal key in the Usage tab, text and JSON` (from 45)
Produces (exact):
- `three Go usage windows in the Usage tab, text and JSON` as specified in R62.

## Acceptance criteria

- [ ] AC1 Device access uses `GET https://opencode.ai/zen/go/v1/usage` with the renewed Bearer and `x-opencode-org-id`. Verify: record one request per selected signed-in account with JSON Accept, no history and no endpoint probing, while a key account still sends 45's request.
- [ ] AC2 A signed-in account's three windows render in both text surfaces and serialize in JSON exactly as 45's do for a key. Verify: run 45's fixtures through a signed-in account.
- [ ] AC3 A signed-out account (R67) shows no reading and sends no usage request. Verify: mark the revision signed out and count requests.
- [ ] AC4 A signed-in 403 clears its reading and reports absence or explicit entitlement failure. Verify: switch accounts, remove a grant and replay a 403 with and without `EntitlementError`.
- [ ] AC5 The R62 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS1 and AS2 with AS3 loopback meters and fixed time. No live quota or reset operation.

## Scope

Owns: access/go-usage.
Touches shared: account enumeration, plan cache and Usage renderer.
Out of scope: reset credits, budgets and changes to other Providers.

## Hints (may be stale)

`apps/cli/src/adapters/input/accounts.rs`, `tui/conversation/panels.rs:326–362`, `crates/ryuzi-engine/src/adapters/output/plan/usage.rs`. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/usage-limits.ts:35–52,98–103,148–187`, `app/src/usage/limits.ts:128–149`, `services/site/src/docs/content/console/go.mdx:286–322`.

## Open questions

None.
