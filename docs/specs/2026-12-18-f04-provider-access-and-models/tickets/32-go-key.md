---
id: f04-provider-access-and-models/32
type: story
title: "Connect and remove an OpenCode Go personal key"
status: ready-for-agent
blocked_by: []
covers: [R58]
areas: [access/go-key]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 32: Connect and remove an OpenCode Go personal key

## Outcome

Demo path: A user can save two labelled Go keys, restart and remove either through `/connect`.

## Why

The paid Provider needs its own access alongside keyless Free. Spec: f04-provider-access-and-models R58 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The Provider registry, masked key form, account changes and DPAPI store (existing).
Produces (exact):
- `opencode-go personal key account` as specified in R58.

## Acceptance criteria

- [ ] AC1 Opening OpenCode Go on a clean profile offers the masked API key form. A saved label appears in the account list after restart and becomes the first default. Verify: replay the panel and reopen the store on Windows.
- [ ] AC2 Cancel, blank input and a simulated protection failure leave existing accounts intact. No key or fragment appears in status, logs, journal, export or plaintext files. Verify: inject a synthetic key and inspect the profile and captured output.
- [ ] AC3 Remove one account through the panel and repeat with `/logout opencode-go LABEL`. Only that account loses access. Logging out the account in use leaves no replacement, preserves history and clears a dependent Active Model. Verify: reopen the two-account profile after each case.
- [ ] AC4 Neither the lane variable nor OpenCode's environment or files establish ordinary Go access. Free remains keyless. Verify: try a fresh profile with synthetic environment values and trace store reads.
- [ ] AC5 The R58 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS2 Login panel and AS6 Windows DPAPI with disposable profiles. No external endpoint.

## Scope

Owns: access/go-key.
Touches shared: Provider registry, account commands and key form.
Out of scope: device option (34), catalog and inference.

## Hints (may be stale)

`apps/cli/src/main.rs:811–817`, `apps/cli/src/adapters/input/tui/conversation/login.rs:131–159,245–275`, `crates/ryuzi-engine/src/adapters/output/credentials.rs:513–535`. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `cli/src/commands/handlers/auth/login.ts:81–89,158–169`, `shared.ts:18–23,48–51`, `core/src/integration.ts:801–819`, `core/src/credential.ts:200–216`. Expose Go even without a saved credential.

## Open questions

None.
