---
id: f12-background-and-delegated-work/47
type: story
title: "Journal workflow calls and compute replay keys"
status: ready-for-agent
blocked_by: [44]
covers: [R66]
areas: [workflow-journal]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 47: Journal workflow calls and compute replay keys

## Outcome

A completed run has an inspectable journal and snapshot. Demo path: run two agents, reopen the journal and compare the entries to their requests.

## Why

Resume must distinguish completed work from a missing or failed call. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `workflow agent calls share a run limit and return their results to the script` (from 44)
Produces (exact, because later tickets and the ledger build on it):
- `a Session run journal and per-call cache with fork, slot and join keys`

## Acceptance criteria

- [ ] AC1 Under the Session write `subagents/workflows/<runId>/journal.jsonl` and route each workflow agent’s transcript into that same run folder (`chunk-dy1shxyf.js`, `rW` call with `transcriptSubdir`). Write a completion snapshot at `workflows/<runId>.json`. Match launched, started, result and failed entries and their order within each call. Verify: AS4 correlate each transcript with its agent id and request markers under 43’s `transcriptDir`. Compare file names and journal contents in the captured profile after success, failure and a parallel run (`chunk-rf97f02t.js` `vre`, `W`, `_6l`, `chunk-gwsjqgy4.js` `We` and `chunk-dy1shxyf.js` `yKs`).
- [ ] AC2 Build the v2 key from SHA-256 of the preceding key, prompt and canonical options separated by NUL. Include schema, model, effort, isolation, agentType, disallowedTools and bashCommandClamp, excluding labels. Preserve parallel and pipeline fork, slot and join chains. Verify: unit tests for each field, reordered keys, labels, sibling completion order and a changed prompt against `chunk-dy1shxyf.js` `Ki`, `Ws`, `mr` and the recorded keys.
- [ ] AC3 Reopen with succeeded, failed, started-only and unreadable entries. Verify: AS4 compare reconstructed hits and misses against `yKs` and `chunk-gwsjqgy4.js` `ze`. Mark interrupted and malformed journal tests source-only where the harness cannot seed an active run.
- [ ] AC4 Add the tests and fixture members to R66 with ticket 47. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. Print mode’s ordinary Agent paths currently discard child records in `application/tools/agent.rs` and `turn_loop.rs`. Reuse the shell’s recorder via 38’s launcher for workflow children. Keep missing general print transcript persistence and journal formats with F06 in the R66 gap. Compare normalized ids, entry payloads and the snapshot to each run's requests. Do not require a fixed order across concurrent slots.

## Scope

Owns: workflow-journal.
Touches shared: workflow agent lifecycle and Session storage. 47 to 51 change 44’s `agent()` host callback. Land one change at a time and rebase after each landing.
Out of scope: resuming execution (54) and server-authored hidden scripts (R72).

## Open questions

None.
