---
id: f04-provider-access-and-models/39
type: story
title: "Stream Go Interactions and verify all five Model routes"
status: draft
blocked_by: [38]
covers: [R60]
areas: [access/go-interactions]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: Stream Go Interactions and verify all five Model routes

## Outcome

Demo path: Select a Go Model advertising `interactions` and receive the reply through the selected API.

## Why

The Go snapshot also lists a Google API with its own event format. Spec: f04-provider-access-and-models R60 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The existing engine Turn and tool events (existing).
- `Go Google streaming transport with scoped x-goog-api-key` (from 38)
Produces (exact):
- `complete Go dispatch for the five R60 APIs` as specified in R60.

## Acceptance criteria

- [ ] AC1 Only an explicit Interactions selection sends `POST https://opencode.ai/inference/go/google/v1beta/interactions`. Send `model`, `input`, `stream: true`, `store: false` and R60's Google headers. Verify: check decompressed bodies and `x-goog-api-key` for key and account separately, with no Bearer.
- [ ] AC2 Stream text, tool calls and usage, preserving the distinction between a tool continuation and a completed reply. Verify: replay `interaction.completed` with and without a pending tool, cancellation, malformed data and premature EOF.
- [ ] AC3 The same selector works through `/model` and `--model opencode-go::<id>` for each supported route. A missing ID, unsafe host or unsupported route sends nothing. Verify: compare all five request captures including R50 consent, exact credentials, Ryuzi identity and response events.
- [ ] AC4 The R60 ledger row names the proof for all five routes and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS2 and AS3 loopback catalog and streams. Separately, only the owner runs one authorized sign-in and a single small prompt on the cheapest suitable Model. Record the actual format and grant outcome without tokens.

## Scope

Owns: access/go-interactions.
Touches shared: Go dispatcher and Interactions codec.
Out of scope: other Google services, service accounts and automatic retries.

## Hints (may be stale)

OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/models-dev/snapshot.txt:1`, `core/src/model-resolver.ts:456–477`, `ai/src/providers/google/interactions.ts:1–6`, `ai/src/providers/google.ts:24–34`, `ai/src/protocols/google-interactions.ts:189–224,476–484,736–764,836–866,977`.

## Open questions

- Deferred by the orchestrator on 2026-12-20. The keyless Go list that day held one chat Model recommending `interactions`, `gemini-4-argon`, and it also declares `generate-content`, which ticket 38 serves. Promote this ticket when a Go Model declares Interactions alone, or the owner asks for it. Its AC3 and AC4 then cover five routes.
