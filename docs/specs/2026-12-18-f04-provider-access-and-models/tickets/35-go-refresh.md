---
id: f04-provider-access-and-models/35
type: story
title: "Renew the OpenCode Go account before expiry"
status: ready-for-agent
blocked_by: [34]
covers: [R65]
areas: [access/go-refresh]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 35: Renew the OpenCode Go account before expiry

## Outcome

Demo path: Reopen a saved account and check its Models across token expiry without repeating device login.

## Why

Discovery and dispatch need the same current grant. Spec: f04-provider-access-and-models R65 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The protected store lock and revision check (existing).
- `Go device grant with account revision, organization, expiry and allowed Model IDs` (from 34)
Produces (exact):
- `current Go access token and organization or a typed renewal failure` as specified in R65.

## Acceptance criteria

- [ ] AC1 At 301 seconds remaining use the saved grant. At 300 seconds or less POST JSON to `https://opencode.ai/console/auth/device/token` with `client_id: opencode-cli`, `grant_type: refresh_token` and the saved refresh token. Verify: count calls under a fake clock with two concurrent readers and one rotation.
- [ ] AC2 Persist both returned tokens and the new expiry together before discovery. Absent or null `org_id` keeps the binding. Verify: fail config after rotation, reopen the store and observe only the new Bearer on the next check.
- [ ] AC3 A changed organization invalidates old access and usage, survives restart as requiring reconnection and cannot receive history. Verify: simulate rotation to a second org, recheck membership and assert no usage or inference until new login.
- [ ] AC4 Return a distinct invalid-grant result for HTTP 400 `invalid_grant`. Timeouts, invalid pairs, failed writes and replacement races stop use without overwriting newer credentials or trying another method. Verify: inject each condition and check stored revisions and redacted failures.
- [ ] AC5 The R65 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS3 loopback device and config handlers, fake clock and AS6 isolated Windows store. No live refresh.

## Scope

Owns: access/go-refresh.
Touches shared: enrollment and locked credential update.
Out of scope: signed-out presentation (41).

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/credentials.rs:604,765,1567–1654`. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/credential.ts:33–34`, `core/src/integration.ts:793–800`, `core/src/plugin/provider/opencode.ts:146–178,872–878`.

## Open questions

None.
