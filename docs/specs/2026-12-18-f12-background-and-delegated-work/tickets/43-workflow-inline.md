---
id: f12-background-and-delegated-work/43
type: story
title: "Workflow launches an inline script as a background Task"
status: ready-for-agent
blocked_by: [41, 42]
covers: [R66]
areas: [workflow-inline]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 43: Workflow launches an inline script as a background Task

## Outcome

A print caller receives a run id before its script completes. Demo path: return args after a timer and read the later notification.

## Why

The local Task connects script results to the Session. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- Session permission rules and background notification handling (existing).
- `literal workflow metadata, validated body and distinct validation and compilation failures` (from 41)
- `workflow globals with asynchronous agent and child workflow callbacks, progress events and budget reads` (from 42)
Produces (exact, because later tickets and the ledger build on it):
- `Workflow`
- `a workflow run` answers `async_launched` with a `runId`
- `the workflow run list` holds the `runId`, title and state of each run

## Acceptance criteria

- [ ] AC1 Offer Workflow eagerly in print mode between ToolSearch and Write. Accept the strings `script`, `name`, `description`, `title`, `scriptPath` and `resumeFromRunId` plus `args`. Match the seven optional members in `subagent-offer-print.json`, `expected.toolDefinitions.Workflow.inputProperties` and `chunk-8d7sd4x9.js` (`Fe`). Preserve untyped args and ignore the legacy title and description inputs. Verify: AS3 first-request comparison including the guidance facts on inline and named scripts, arguments, paths, background completion and resume.
- [ ] AC2 Under an allow rule, launch an inline script as `local_workflow` with `status` `async_launched`, `taskId`, `taskType` `local_workflow`, `workflowName`, `summary`, `transcriptDir` (the Session’s `subagents/workflows/<runId>` folder per `chunk-rf97f02t.js`, `vre`) and `runId` (`wf_` plus 12 generated characters). The Session run list tracks id, title and state. Match the notification timing and result. Verify: AS3 stream-json cases returning nested args, logging a phase and budget, waiting on a timer and throwing. Compare launch, running and final states to `chunk-8d7sd4x9.js` (`call`) and the captured requests. Check the internal result members separately from what the recording exposes on the wire. Ticket 46 supplies `scriptPath` and 47 writes the transcripts.
- [ ] AC3 With no rule, an ask rule or a deny rule, compare refusal, `permission_denials` and absence of a run. Check a whole-tool allow separately. Verify: AS3 replay of each case against `checkPermissions` and the mock request count.
- [ ] AC4 Require `script`, `name` or `scriptPath` (`Must provide script, name, or scriptPath`). Reject invalid metadata, inline randomness, invisible controls and compile failures before any Task starts. Verify: AS3 cases with no script, a missing meta name, Math.random, a control character and a reserved identifier in a valid body. Record the other checks of 41 AC3 separately, including a clock read, a zero-argument Date construction, dynamic import, with and await using. Compare the first failing stage and absence of launch. Distinguish `Invalid workflow script:` (code 2), `Workflow scripts must be deterministic:` (4), file controls invisible to approval (17) and `Workflow script has a syntax error and was not launched:`. Test inline controls against `Fe` separately. Use a prepared named file with a control in the body for code 17 at 45. Compare error marks and short functional prefixes exactly, then rule and location by facts (`chunk-8d7sd4x9.js`, `validateInput` and `mapToolResultToToolResultBlockParam`).
- [ ] AC5 Add the tests and fixture members to R66 with ticket 43. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. Use one main request followed by the call result and any notification requests. Compare the launch and notice facts for identity, state, result and handling of the end. Guard the tool list in `apps/cli/tests/common/mod.rs`.

## Scope

Owns: workflow-inline.
Touches shared: tool registry, permission dispatch and print Task notifications.
Out of scope: agent requests (44), named and path inputs (45 and 46), resume (54), shell (53) and F01 record shapes.

## Open questions

None.
