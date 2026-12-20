---
id: f04-provider-access-and-models/36
type: story
title: "Sign out of the selected OpenCode Go account locally"
status: ready-for-agent
blocked_by: [35]
covers: [R66]
areas: [access/go-sign-out]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 36: Sign out of the selected OpenCode Go account locally

## Outcome

Demo path: Run `/logout opencode-go` with two saved accounts and reopen the Session offline.

## Why

A local sign-out must survive concurrent renewal. Spec: f04-provider-access-and-models R66 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The existing logout and account removal commands (existing).
- `current Go access token and organization or a typed renewal failure` (from 35)
Produces (exact):
- `local Go grant removal and revision invalidation` as specified in R66.

## Acceptance criteria

- [ ] AC1 Bare logout with Go active, Provider logout, labelled removal, `ryuzi auth logout opencode-go` and panel removal delete only the selected grant. Verify: check the remaining labels and local success with the stub disconnected and zero revocation calls.
- [ ] AC2 Removing the account in use drops its Model access and cached usage without selecting its sibling or clearing history. Removing an inactive label leaves current access intact. Verify: compare reopened Session and profile state in both cases.
- [ ] AC3 A delayed refresh cannot recreate the deleted account or alter a replacement with the same label. Verify: pause the token stub, remove the account, release the response and inspect saved revisions and the next access check.
- [ ] AC4 The R66 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS1 logout, AS2 account list and AS6 disposable store with a loopback device server.

## Scope

Owns: access/go-sign-out.
Touches shared: logout handling and credential revision checks.
Out of scope: remote revocation and changes to ChatGPT logout.

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/enrollment.rs:640–700,2118`, `apps/cli/src/adapters/input/tui/conversation/login.rs:462`. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/integration.ts:841–858` only revokes if registered. `core/src/plugin/provider/opencode.ts:104–181` registers no revoke hook.

## Open questions

None.
