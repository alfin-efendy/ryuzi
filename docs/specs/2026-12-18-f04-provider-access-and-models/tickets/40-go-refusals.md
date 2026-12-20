---
id: f04-provider-access-and-models/40
type: story
title: "Explain Go authentication, entitlement and limit refusals"
status: ready-for-agent
blocked_by: [37]
covers: [R61]
areas: [access/go-refusals]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: Explain Go authentication, entitlement and limit refusals

## Outcome

Demo path: A refused Turn names OpenCode Go, the HTTP status and the next action without printing the request.

## Why

A subscription refusal needs a different answer from a bad key. Spec: f04-provider-access-and-models R61 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- Interactive and print error presentation (existing).
- `Go stream with scoped request headers, reply events and structured HTTP failures` (from 37)
Produces (exact):
- `safe Go authentication, entitlement and limit answers retaining HTTP status` as specified in R61.

## Acceptance criteria

- [ ] AC1 A key 401 directs the user to `/connect`. A device 401 identifies refused authentication. Only a 403 `error.type` of `EntitlementError` with the subscription-required reason says “OpenCode Go subscription required.” Verify: replay these and a different 403 through the shell and print mode.
- [ ] AC2 HTTP 429 reports the limit, known `GoUsageLimitError` window and available wait or reset. Prefer `retry-after-ms` over `Retry-After` seconds or HTTP date. Verify: check conflicting, missing and invalid values under a fixed clock and ensure no invented delay.
- [ ] AC3 Untrusted error text cannot echo key fragments, tokens or headers. A refusal alone never switches billing, clears a saved key or dispatches to Free. Verify: supply synthetic secret echoes, inspect output and journal and count destinations.
- [ ] AC4 The R61 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS1, AS2 and AS3 with loopback error envelopes. No live refusals required.

## Scope

Owns: access/go-refusals.
Touches shared: Go error mapping and notices.
Out of scope: session recheck (41) and general F05 retry policy.

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/catalog.rs:1417–1463` illustrates safe error handling. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/session/to-session-error.ts:52–67,141–166`, `ai/src/route/executor.ts:56–69`, `services/site/src/docs/content/console/go.mdx:317–322`.

## Open questions

None.
