---
id: f12-background-and-delegated-work/48
type: story
title: "Select the Model and effort for workflow agents"
status: ready-for-agent
blocked_by: [04, 44]
covers: [R66]
areas: [workflow-model]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 48: Select the Model and effort for workflow agents

## Outcome

Different script calls can select their own Model and effort. Demo path: compare two requests with and without a forced Model.

## Why

The tool guidance and the actual request must agree about overrides. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `sub-agent Model and effort resolution from call, definition and environment` (from 04)
- `workflow agent calls share a run limit and return their results to the script` (from 44)
Produces (exact, because later tickets and the ledger build on it):
- `workflow Model and effort selection with forced overrides`

## Acceptance criteria

- [ ] AC1 Use the call's model and effort when permitted. Compare inherited values with the main Model, sub-agent defaults and explicit overrides. Verify: AS3 record each alone and paired, including an invalid alias, and compare the resolved Model and effort on each request (`chunk-dy1shxyf.js`, `jo` and the agent options).
- [ ] AC2 Apply `RYUZI_WORKFLOW_SUBAGENT_MODEL` unless empty or inherit. With `RYUZI_SUBAGENT_MODEL_FORCE`, use the workflow override only when it matches the raw setting. Ignore the call option and remove Model choice from guidance. Route the ignored-option message to Ryuzi’s debug log (`chunk-dy1shxyf.js`, `t` at the Model override). Exclude that line from recording comparisons. Verify: AS3 record unset, empty, inherit, conflicting and forced cases with the corresponding `CLAUDE_CODE_WORKFLOW_SUBAGENT_MODEL` and `CLAUDE_CODE_SUBAGENT_MODEL_FORCE` variables. Test raw mismatch against `chunk-fm7v07zc.js` `vAt` and mark it source-only when unavailable.
- [ ] AC3 Add the tests and fixture members to R66 with ticket 48. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. Compare effective values and whether the guidance permits a Model choice and the log explains the override.

## Scope

Owns: workflow-model.
Touches shared: workflow agent request settings and Model option guidance. 47 to 51 change 44’s `agent()` host callback. Land one change at a time and rebase after each landing.
Out of scope: catalog aliases (F04) and prefix timing (52).

## Open questions

None.
