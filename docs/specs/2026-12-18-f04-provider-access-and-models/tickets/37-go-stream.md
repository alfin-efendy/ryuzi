---
id: f04-provider-access-and-models/37
type: story
title: "Stream Go Chat Completions, Responses and Messages with a personal key"
status: ready-for-agent
blocked_by: [33]
covers: [R60]
areas: [access/go-stream]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 37: Stream Go Chat Completions, Responses and Messages with a personal key

## Outcome

Demo path: Submit a synthetic Turn on each OpenAI and Anthropic Go route with a personal key.

## Why

The three existing stream formats need Go endpoints, headers and billing isolation. Spec: f04-provider-access-and-models R60 (ADR 0084). The signed-in account's access to the same routes is ticket 44 (split on 2026-12-20 so the key and account work run in parallel).

## Interfaces

Consumes (exists at this ticket's base):
- The engine Provider port, streaming codecs and history consent check (existing).
- `opencode-go personal key account` (from 32)
- `Go catalog in source order with exact ID, selected API, limits, capabilities, family and prices` (from 33)
Produces (exact):
- `Go stream with scoped request headers, reply events and structured HTTP failures` as specified in R60.

## Acceptance criteria

- [ ] AC1 POST beneath `https://opencode.ai/inference/go`. Chat uses `/openai/v1/chat/completions`, messages, streaming and usage. Responses uses `/openai/v1/responses`, input, streaming, no storage and encrypted reasoning inclusion. Both send only Bearer with the key. Verify: decode loopback bodies and check exact IDs, token fields, tools, deltas and final usage.
- [ ] AC2 Messages uses `/anthropic/v1/messages`, `messages`, `max_tokens`, streaming and R60's version and beta headers. Send `x-api-key` with the personal key. Verify: capture Claude, Qwen and an explicit Messages override, including a tool reply.
- [ ] AC3 Use Go's identity module and R60's JSON, gzip, Ryuzi identity, project, Session, parent and affinity headers. Verify: compare parent and child goldens, ensure no Free aliases or fingerprint and no credentials on redirects.
- [ ] AC4 A missing key and a rejected history transfer send nothing. After consent only a new prompt can release history. Verify: record destinations, cancellation and prompt count. Check that a refusal retains status, typed reason and wait for R61 without leaking credentials.
- [ ] AC5 The R60 ledger row names this route proof and leaves GenerateContent to 38, account access to 44 and Interactions to 39. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS3 loopback POST and streaming fixtures with a personal key. Run the wire identity guard. Leave R60 open for Google.

## Scope

Owns: access/go-stream.
Touches shared: Go dispatch and existing codec bindings.
Out of scope: Google protocols, the signed-in account (44), refusal wording and live spending.

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/opencode.rs` is Free only. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/model-resolver.ts:257–259,304–346,456–477`, `core/src/session/model-request.ts:497–511`, `ai/src/provider.ts:278–288`, `ai/src/providers/opencode.ts:24–55`, `ai/src/providers/open-responses-options.ts:7–10`, `ai/src/route/auth.ts:128–152`. Under `ai/src/protocols/` see `shared.ts:542–563`, `openai-chat.ts:39,840–855`, `openai-responses.ts:26,398–404`, `open-responses.ts:780–806`, `anthropic-messages.ts:970–978,1516–1579`.

## Open questions

None.
