---
id: f12-background-and-delegated-work/52
type: story
title: "Hold same-prefix workflow agents for the first reply"
status: ready-for-agent
blocked_by: [44]
covers: [R66]
areas: [workflow-stagger]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 52: Hold same-prefix workflow agents for the first reply

## Outcome

Calls sharing a prompt prefix can reuse a warm cache. Demo path: hold one reply and compare sibling start times with staggering enabled and disabled.

## Why

Waiting for cache warmth and waiting for a free worker are separate conditions. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `workflow agent calls share a run limit and return their results to the script` (from 44)
Produces (exact, because later tickets and the ledger build on it):
- `same-prefix agents share the first-response wait`

## Acceptance criteria

- [ ] AC1 Build the prefix key from Model, effort, agent type, tool names, schema hash, working directory and shared head when present. Validate `sharedHeadLength` as a nonnegative safe integer. Verify: vary one component at a time in unit tests and record identical and distinct prefix cases (`chunk-dy1shxyf.js`, `mi` and sharedHeadLength).
- [ ] AC2 Wait for the first sibling response or the configured cap. Use `RYUZI_WORKFLOW_PREFIX_STAGGER_MS` as an integer of at least zero, default 5000 ms. The reference’s `DISABLE_PROMPT_CACHING` sets the hold to zero. Consume f07/19’s switch if available. Otherwise name f07/R29 in R66’s gap. The Ryuzi switch has no agreed name. A response warms the key for 270000 ms. Verify: AS3 record default, zero, invalid, shorter cap and disabled caching with two allowed slots. Compare arrival and first-response intervals. Use a controlled clock to test expiry, cancellation and failure (`chunk-dy1shxyf.js`, `Ds`, `Ns`, `qi`, `Xi` and `chunk-gw03y702.js` `HO`).
- [ ] AC3 Add the tests and fixture members to R66 with ticket 52. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. Set `CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS` in the comparator. Compare timing inequalities, avoiding absolute scheduler delays. Mark simulated expiry as source-only.

## Scope

Owns: workflow-stagger. Read each key component as resolved at spawn, using defaults before 48 to 51 land. Those tickets change the inputs.
Touches shared: workflow worker start and first response events.
Out of scope: Provider cache implementation.

## Open questions

None.
