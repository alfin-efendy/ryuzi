---
id: f04-provider-access-and-models/41
type: story
title: "Ask for a new OpenCode login after revocation"
status: ready-for-agent
blocked_by: [36, 44]
covers: [R67]
areas: [access/go-signed-out]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: Ask for a new OpenCode login after revocation

## Outcome

Demo path: A revoked Console session directs the user back to `/connect` and stops using that grant.

## Why

An expired access token can be renewed. A revoked session requires the user. Spec: f04-provider-access-and-models R67 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The sign-in panel and account status (existing).
- `local Go grant removal and revision invalidation` (from 36)
- `safe Go authentication, entitlement and limit answers retaining HTTP status` (from 40)
- `current Go access token and organization or a typed renewal failure` (from 35)
- `Go stream with the signed-in account's access token and organization` (from 44)
Produces (exact):
- `Go account resolution that stops on OpencodeConsole.SignedOut` as specified in R67.

## Acceptance criteria

- [ ] AC1 Refresh HTTP 400 `invalid_grant` and config HTTP 401 `_tag: Unauthorized` mark only the affected revision signed out. Show “Reconnect OpenCode Console to continue.” with `/connect`. Verify: replay each answer and check shell and CLI status across restart.
- [ ] AC2 On a device inference 401 or 403 recheck config once with the access Bearer and `x-org-id`. A confirmed signed-out result stops use. A typed SSO challenge calls for SSO. Otherwise preserve the original refusal. Verify: compare calls for valid config, SSO, timeout, bare 401 and key-only cases. Never resend the prompt.
- [ ] AC3 After sign-out no renewal, inference, usage or fallback can consume that grant. A successful new device login restores access. Verify: count requests before and after reconnection with a saved key present, including a delayed failure for the old revision.
- [ ] AC4 The R67 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS1 and AS2 with AS3 loopback token, config and inference endpoints. No real revocation.

## Scope

Owns: access/go-signed-out.
Touches shared: account resolution, persisted grant state and refusal presentation.
Out of scope: remote logout and SSO implementation.

## Hints (may be stale)

OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/plugin/provider/opencode.ts:57–65,84–102,146–156,538–565,590–609,662–674`, `core/src/console-access.ts:17–23`.

## Open questions

None.
