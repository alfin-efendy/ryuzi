---
id: f04-provider-access-and-models/38
type: story
title: "Stream Go GenerateContent for a Google Model"
status: ready-for-agent
blocked_by: [37]
covers: [R60]
areas: [access/go-gemini]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: Stream Go GenerateContent for a Google Model

## Outcome

Demo path: Select a Go Model advertising `generate-content` and receive a streamed reply.

## Why

The Google streaming endpoint differs from the non-streaming documentation example. Spec: f04-provider-access-and-models R60 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The engine Turn and tool events (existing).
- `Go stream with scoped request headers, reply events and structured HTTP failures` (from 37)
Produces (exact):
- `Go Google streaming transport with scoped x-goog-api-key` as specified in R60.
- `complete Go dispatch for the four R60 APIs` as specified in R60: Chat Completions, Responses, Messages and GenerateContent.

## Acceptance criteria

- [ ] AC1 POST to `https://opencode.ai/inference/go/google/v1beta/models/<id>:streamGenerateContent?alt=sse` with the exact ID as one safe segment. Send `x-goog-api-key` with the key or current access token, no Bearer. Verify: capture both credentials separately and assert the common R60 headers, compression and no ID path escape.
- [ ] AC2 Encode `contents`, optional `systemInstruction` and `generationConfig` and advertised tools. Map text chunks, function calls and results, completion and usage to the engine. Verify: replay a multi-event SSE reply and capture the tool continuation.
- [ ] AC3 Cancellation interrupts reading. A truncated stream or HTTP failure never becomes a completed Turn or switches API. Verify: disconnect the stub mid-event and compare terminal events, error status and request count.
- [ ] AC4 Until ticket 39 lands, R60's selection treats `interactions` as unsupported. A Model whose `recommended_api` is `interactions` and that also declares `generate-content` streams through GenerateContent. A Model that declares only `interactions` is not offered in `/model` and `--model` rejects it before any request. Verify: a catalog fixture with both shapes (the first copied from `gemini-4-argon` in the 2026-12-20 Go list) and the request capture.
- [ ] AC5 The R60 ledger row names the proof for the four routes and records Interactions as deferred to 39. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS3 loopback JSON and SSE fixtures. Closes R60 for the four routes Ryuzi speaks.

## Scope

Owns: access/go-gemini.
Touches shared: Go dispatcher and Google transport.
Out of scope: Google Interactions and live proof.

## Hints (may be stale)

OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/models-dev/snapshot.txt:1`, `core/src/model-resolver.ts:456–477`, `core/src/session/model-request.ts:497–511`, `ai/src/providers/google.ts:24–34`, `ai/src/protocols/gemini.ts:438–452,871–875`, `ai/src/protocols/shared.ts:542–563`.

## Open questions

None.
