---
id: f04-provider-access-and-models/44
type: story
title: "Stream Go requests with a signed-in OpenCode account"
status: ready-for-agent
blocked_by: [35, 38, 40]
covers: [R60, R61]
areas: [access/go-account-stream]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: Stream Go requests with a signed-in OpenCode account

## Outcome

Demo path: Submit a synthetic Turn on each of the four Go routes with a signed-in OpenCode account instead of a personal key.

## Why

Tickets 37 and 38 stream with a personal key. The account's renewed access token, its organization and its own 401 answer come here, split on 2026-12-20 so the key and account work run in parallel. Spec: f04-provider-access-and-models R60 and R61 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The engine Provider port and history consent check (existing).
- `current Go access token and organization or a typed renewal failure` (from 35)
- `complete Go dispatch for the four R60 APIs` (from 38)
- `safe Go authentication, entitlement and limit answers retaining HTTP status` (from 40)
Produces (exact):
- `Go stream with the signed-in account's access token and organization` as specified in R60 and R61.

## Acceptance criteria

- [ ] AC1 With a signed-in account, Chat Completions, Responses and Messages send `Authorization: Bearer <current access token>` and no `x-api-key`. GenerateContent sends the access token as `x-goog-api-key`, no Bearer. The token is the one 35 renews before dispatch. Verify: loopback captures of all four routes with a synthetic device grant, one grant expiring within five minutes that is renewed first, and no refresh token on the wire.
- [ ] AC2 Forward only the org headers R60 configures for device access, matching the grant's organization. A mismatched org header sends nothing. Verify: compare parent and child goldens with a matching, a missing and a mismatched organization, and check that no credential follows a redirect.
- [ ] AC3 A signed-in account's inference 401 identifies refused authentication, distinct from a key 401's direction to `/connect` (R61). Verify: replay both 401s through the shell and print mode and compare the text.
- [ ] AC4 A typed renewal failure sends no inference request and keeps the Turn's history. Only a new prompt retries. Verify: count destinations and prompts after a failed renewal.
- [ ] AC5 The R60 and R61 ledger rows name the account proofs and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS3 loopback token and streaming fixtures with a synthetic device grant. Run the wire identity guard. No real sign-in.

## Scope

Owns: access/go-account-stream.
Touches shared: Go dispatch credentials and refusal presentation.
Out of scope: revocation and the signed-out stop (41), usage (42), Interactions (39) and live spending.

## Hints (may be stale)

OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/model-resolver.ts:304–346,456–477`, `ai/src/route/auth.ts:128–152`, `ai/src/providers/opencode.ts:24–55`, `core/src/plugin/provider/opencode.ts:538–565,590–609`.

## Open questions

None.
