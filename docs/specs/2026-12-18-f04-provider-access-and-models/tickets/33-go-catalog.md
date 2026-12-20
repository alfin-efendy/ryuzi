---
id: f04-provider-access-and-models/33
type: story
title: "List Go Models and resolve their advertised APIs"
status: ready-for-agent
blocked_by: [32]
covers: [R59]
areas: [access/go-catalog]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: List Go Models and resolve their advertised APIs

## Outcome

Demo path: Reload `/model` and select a provider-qualified Go ID from the current catalog.

## Why

The public list changes independently of Free. Spec: f04-provider-access-and-models R59 (ADR 0084).

## Interfaces

Consumes (exists at this ticket's base):
- The existing Model resolver and picker (existing).
- `opencode-go personal key account` (from 32)
Produces (exact):
- `Go catalog in source order with exact ID, selected API, limits, capabilities, family and prices` as specified in R59.

## Acceptance criteria

- [ ] AC1 Discovery and reload each issue a keyless `GET https://opencode.ai/inference/go/v1/models` with Ryuzi's User-Agent and no Session data. Verify: serve two different lists on loopback and compare requests and picker rows.
- [ ] AC2 Decode the R59 list and fields including per-plan `go.monthly_usage`. Keep sparse chat rows and their exact IDs. Skip blank IDs, deprecated, free-only and incompatible entries. Keep missing prices unknown. Verify: compare ordered normalized rows and display names with the synthetic input.
- [ ] AC3 A recommended eligible API wins over the first eligible entry. Check the five base and SDK pairs of R60. Skip conflicting or unsupported declarations. Only absent declarations default Claude and Qwen to Messages and others to Chat. Verify: table tests include an explicitly routed Qwen, unknown SDK, foreign host and reversed API order.
- [ ] AC4 Identical Free and Go IDs remain distinct. Reload leaves a usable Active Model unchanged. Empty, malformed or unreachable lists and vanished IDs produce visible errors before inference. Verify: check the picker, print resolver and zero POSTs.
- [ ] AC5 The R59 ledger row names the proof and any outstanding live check. Verify: regenerate the index and run `make docs-check`.

## Test seam

Offline. AS2 picker and AS3 changing loopback catalog. Until a route lands, fail before sending on that route.

## Scope

Owns: access/go-catalog.
Touches shared: Model discovery and resolver.
Out of scope: account filtering (34) and protocol bodies.

## Hints (may be stale)

`crates/ryuzi-engine/src/adapters/output/catalog.rs:1304–1396` handles Free. OpenCode v2.5.1 paths start at `packages/` except `services/`. See `core/src/models-dev/snapshot.txt:1`, `core/src/models-dev.ts:70–129,242–265,394–447,842–845,950–956,1055–1071`, `ai/script/catalog.ts:13–49`, `app/src/providers/models/presets.ts:197`. See `services/site/src/docs/content/console/go.mdx:202–225`, `api/models.mdx:156–196`, `api/inference.mdx:54–88`.

## Open questions

None.
