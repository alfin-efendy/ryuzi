---
id: f12-background-and-delegated-work/49
type: story
title: "Narrow workflow agents by type and tool rules"
status: ready-for-agent
blocked_by: [03, 05, 44]
covers: [R66]
areas: [workflow-agent-types]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 49: Narrow workflow agents by type and tool rules

## Outcome

A workflow can request a built-in or Session agent and narrow its tools. Demo path: ask for a reviewer and check its allowed tools.

## Why

Selecting a definition must preserve the Session's permission rules. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `the built-in type registry and fork inheritance` (from 03)
- `Session agent definitions with prompt and narrowed tools` (from 05)
- `workflow agent calls share a run limit and return their results to the script` (from 44)
Produces (exact, because later tickets and the ledger build on it):
- `workflow agent type selection and tool restrictions`

## Acceptance criteria

- [ ] AC1 Resolve `agentType` from active definitions. Compare role, instruction facts, available tools and unknown-type refusal. Verify: AS3 print cases for default, Explore, a restricted `--agents` definition, a missing name and a blocked type (`chunk-dy1shxyf.js`, activeAgents and its call to `FQs` in `chunk-apeq4vjx.js`).
- [ ] AC2 Apply `disallowedTools` and `bashCommandClamp` arrays. Validate nonempty, trimmed Bash rules before spawning. Verify: AS3 cases for allowed and excluded tools, valid and malformed clamps, a command outside the clamp and an existing deny rule. Compare requests, permission outcomes and whether a child starts (`chunk-dy1shxyf.js`, `bs` and bashCommandClamp validation).
- [ ] AC3 Add the tests and fixture members to R66 with ticket 49. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. Use only refused commands in sandbox measurements. Check allowed command evaluation with a mock effect. Include any missing F10 agent contributions in R66's gap.

## Scope

Owns: workflow-agent-types.
Touches shared: workflow child judgement and agent registry. 47 to 51 change 44’s `agent()` host callback. Land one change at a time and rebase after each landing.
Out of scope: plugin agent discovery (F10) and general permission policy.

## Open questions

None.
