---
id: f04-provider-access-and-models/37
type: story
title: "Stream Go Chat Completions, Responses and Messages"
status: ready-for-agent
blocked_by: [35]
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

# 37: Stream Go Chat Completions, Responses and Messages

## Outcome

Demo path: Submit a synthetic Turn on each OpenAI and Anthropic Go route, using either access method.

## Why

The three existing stream formats need Go endpoints, headers and billing isolation. Spec: f04-provider-access-and-models R60 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The engine Provider port, streaming codecs and history consent check (existing).
- `current Go access token and organization or a typed renewal failure` (from 35)
Produces (exact):
- `Go stream with scoped request headers, reply events and structured HTTP failures` as specified in R60.

## Acceptance criteria

- [ ] AC1 POST beneath `https://opencode.ai/inference/go`. Chat uses `/openai/v1/chat/completions`, messages, streaming and usage. Responses uses `/openai/v1/responses`, input, streaming, no storage and encrypted reasoning inclusion. Both send only Bearer with the key or current access token. Verify: decode loopback bodies and check exact IDs, token fields, tools, deltas and final usage.
- [ ] AC2 Messages uses `/anthropic/v1/messages`, `messages`, `max_tokens`, streaming and R60's version and beta headers. Send `x-api-key` for a personal key and Bearer alone for an account. Verify: capture Claude, Qwen and an explicit Messages override, including a tool reply.
- [ ] AC3 Use Go's identity module and R60's JSON, gzip, Ryuzi identity, project, Session, parent and affinity headers. Forward only matching configured org headers for device access. Verify: compare parent and child goldens, ensure no Free aliases or fingerprint, no refresh token and no credentials on redirects.
- [ ] AC4 Missing grants, rejected history transfer and mismatched org headers send nothing. After consent only a new prompt can release history. Verify: record destinations, cancellation and prompt count. Check that a refusal retains status, typed reason and wait for R61 without leaking credentials.
- [ ] AC5 The R60 ledger row names this route proof and the remaining Google work under 39. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS3 loopback POST and streaming fixtures for both methods. Run the wire identity guard. Leave R60 open for Google.

## Scope

Owns: access/go-stream.
Touches shared: Go dispatch and existing codec bindings.
Out of scope: Google protocols, refusal wording and live spending.

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/opencode.rs:274–329` is Free only. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/model-resolver.ts:257–259,304–346,456–477`, `core/src/session/model-request.ts:497–511`, `ai/src/provider.ts:278–288`, `ai/src/providers/opencode.ts:24–55`, `ai/src/providers/open-responses-options.ts:7–10`, `ai/src/route/auth.ts:128–152`. Under `ai/src/protocols/` see `shared.ts:542–563`, `openai-chat.ts:39,840–855`, `openai-responses.ts:26,398–404`, `open-responses.ts:780–806`, `anthropic-messages.ts:970–978,1516–1579`.

## Open questions

None.
