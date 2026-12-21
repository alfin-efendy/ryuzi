---
id: f12-background-and-delegated-work/51
type: story
title: "Return validated objects from workflow agents"
status: ready-for-agent
blocked_by: [44]
covers: [R66]
areas: [workflow-schema]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 51: Return validated objects from workflow agents

## Outcome

A script reads fields of an agent's structured answer. Demo path: return one validated field from a call with schema.

## Why

The bundled workflow consumes structured results at each stage. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- StructuredOutput in `application/tools/structured_output.rs` and the validator in `domain/json_schema.rs` (existing).
- `workflow agent calls share a run limit and return their results to the script` (from 44)
Produces (exact, because later tickets and the ledger build on it):
- `workflow schema calls return validated objects or null`

## Acceptance criteria

- [ ] AC1 With `schema`, constrain only that child and return the validated object to the script. Without it preserve the text path. Verify: AS3 compare offers, requests and returned values for a valid object, plain text and an invalid object followed by a valid one (`chunk-dy1shxyf.js`, `Rs` and judgeSchema).
- [ ] AC2 Match the response to malformed schemas, repeated invalid answers and an agent ending without a valid object, including null where observed. Verify: AS3 record each failure to its terminal outcome. Test concurrent siblings with independent validation attempts. Compare the required fields and retry guidance as facts.
- [ ] AC3 Add the tests and fixture members to R66 with ticket 51. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. Inspect the actual structured tool name and schema on the wire. Use scripted tool calls, and identical valid responses when siblings run together.

## Scope

Owns: workflow-schema.
Touches shared: workflow result handling and child tool judgement. 47 to 51 change 44’s `agent()` host callback. Land one change at a time and rebase after each landing.
Out of scope: changing the main print schema policy.

## Open questions

None.
