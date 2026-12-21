---
id: f12-background-and-delegated-work/44
type: story
title: "Workflow agents run together under a per-run limit"
status: ready-for-agent
blocked_by: [38, 43]
covers: [R66]
areas: [workflow-agents]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: Workflow agents run together under a per-run limit

## Outcome

One Workflow runs concurrent agents while the main conversation continues. Demo path: launch three calls under a limit of two and hold the first two replies.

## Why

Script concurrency needs a waiting gate distinct from Agent tool refusal. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `the engine launcher accepts a child request, permission channel and cancellation handle and returns the child id and a completion with usage and outcome` (from 38)
- `a workflow run` (from 43)
Produces (exact, because later tickets and the ledger build on it):
- `workflow agent calls share a run limit and return their results to the script`

## Acceptance criteria

- [ ] AC1 Use the shared child runner for `agent(prompt, opts?)`. The default `workflow-subagent` uses available tools minus SendUserMessage, Agent and Workflow. Do not create Agent-tool Tasks or run their progress summarizer. Verify: AS3 record a single call and a failure after one result. Compare prompt, role, tools, label, phase, result, Session usage and the single Workflow notification against `chunk-dy1shxyf.js` (`gr`, `dn`, call to `rW`). Resolve the names via `chunk-1f6nf5nf.js` `C_o`, `chunk-wq37kqkc.js` `Ic` and `chunk-0v69peg1.js` `yt`.
- [ ] AC2 Share one counting gate across a run. Excess calls wait and release slots on completion, failure or cancellation. Verify: AS3 recordings of three parallel thunks and a two-stage pipeline, with limits one and two and stagger set to zero. Hold replies to show overlap, a queued third call, ordered results and independent stage advancement. Test independent runs and cancellation with controlled workers.
- [ ] AC3 Use available processors minus two, clamped to 2–16 locally. Only a hosted runner declaring a fresh machine per Session doubles processors (`chunk-1fxgzmkf.js`, `_vr`). Leave that variant in R66’s gap. A digits-only `RYUZI_WORKFLOW_MAX_CONCURRENT_AGENTS` of 1–256 replaces the formula. Verify: unit tests at both limits, invalid overrides and local clamping against `chunk-8srvyna2.js` `pjo`, `chunk-8f81z438.js` `k$r` and `chunk-gw03y702.js` `GO`. Record the override using `CLAUDE_CODE_WORKFLOW_MAX_CONCURRENT_AGENTS`.
- [ ] AC4 Enforce the 1000-call cap and any supplied hard token target. Preserve in-flight results at budget exhaustion. For `stallMs`, retry ordinary stalls up to five times. Verify: simulated workers for cap boundaries, exhausted and absent targets, recovery and exhaustion (`chunk-8srvyna2.js` `$oa`, `joa` and `chunk-dy1shxyf.js` `ro`, `Bs`). Record one brief stall followed by success. Leave any missing F05 budget or idle-timeout support in the gap.
- [ ] AC5 Apply the Session’s permission mode to the default workflow agent. Let 38’s permission channel handle its own questions separately from Workflow approval (`chunk-dy1shxyf.js`, `Tt.mode` and `rW` with `canUseTool:bo` and `isAsync:!1`, `chunk-4zpg8dzx.js`, `shouldAvoidPermissionPrompts`). Verify: AS3 record an allowed Workflow whose agent requests Write under an ask rule. Print cannot answer. Check the refusal, any denial record and absence of the file. Compare with an allowed Write. Keep missing F01 fields in R66’s gap.
- [ ] AC6 Add the tests and fixture members to R66 with ticket 44. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. Use print stream-json and identifiable prompts with `CLAUDE_CODE_WORKFLOW_PREFIX_STAGGER_MS=0`. Replay the same scripts without translation.

## Scope

Owns: workflow-agents.
Touches shared: Workflow host callbacks and worker accounting.
Out of scope: Agent-tool limits, server Sessions, the remaining options in 48–52 and F05 budget policy.

## Open questions

None.
