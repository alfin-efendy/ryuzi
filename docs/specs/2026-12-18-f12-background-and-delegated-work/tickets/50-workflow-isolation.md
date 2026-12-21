---
id: f12-background-and-delegated-work/50
type: story
title: "Run a workflow agent in a temporary worktree"
status: ready-for-agent
blocked_by: [26, 44]
covers: [R66]
areas: [workflow-isolation]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 50: Run a workflow agent in a temporary worktree

## Outcome

A workflow agent edits a private checkout. Demo path: compare two siblings with and without a file change.

## Why

Script isolation uses the Agent worktree lifecycle. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `an isolated child runs in a temporary worktree and returns its retained path and branch on change` (from 26)
- `workflow agent calls share a run limit and return their results to the script` (from 44)
Produces (exact, because later tickets and the ledger build on it):
- `workflow agent worktree isolation`

## Acceptance criteria

- [ ] AC1 With `isolation: 'worktree'` start in a private worktree. Compare the script result, retained branch and checkout after a relative Write and cleanup after no changes. Verify: AS3 and AS4 replay both cases plus a non-repository refusal against `chunk-dy1shxyf.js` isolation handling and the recorded repository state.
- [ ] AC2 Concurrent isolated children leave the Session's directory unchanged. Verify: hold both requests, compare the two working directories and check each child's files and branches after completion. Include an interrupted child in an AS4 cleanup test and mark any unmeasured cancellation in the gap.
- [ ] AC3 Refuse `agent()` with `isolation: "remote"` before starting a worker (`chunk-dy1shxyf.js`, `fe?.isolation`). The script receives an error identifying remote isolation as unavailable in this build. Verify: AS3 record a script that catches and returns the error. Compare its facts and assert no child request or worktree.
- [ ] AC4 Add the tests and fixture members to R66 with ticket 50. Keep R66 partial and preserve earlier proof. Name outstanding slices, F10 plugin contributions and any missing F01 Task records or F10 hooks in the gap. Identify source-only cases as unmeasured. Verify: commit the regenerated index and run `make docs-check`.

## Test seam

Record first through the measurement harness on loopback without sign-in. Run one comparator process at a time. Keep each case entirely print or entirely terminal and prepare files only before its first launch. Save normalized cases under `tests/fixtures/background/`. Follow a recording over the ticket and report the difference. Stop for a conflict with source, two unresolved behaviours or a decision needing an unplanned ADR. Match names, types, parsed text and screen rows exactly after identity substitutions (ADRs 0001, 0003–0005). Compare Model guidance by the facts specified here, using Ryuzi's own wording per Provider (ADRs 0025 and 0079). Use an allow rule for Workflow except in permission cases. The mock shares one reply queue. Use interchangeable replies for concurrent requests, compare them as a set and assert order only where the script orders it.

Record the print cases above separately. In the case's `env`, add Git's `cmd` directory to the harness PATH, set `GIT_ALLOW_PROTOCOL=file`, `GIT_TERMINAL_PROMPT=0` and point `GIT_SSH_COMMAND` at a logging stub that exits 255. Check it never runs (product-parity/D38, register wave 9). Seed commits and local repositories in `prepare`. Use distinguishable prompts, identical read-only replies in the overlap case and an allowed Write only in the single-child edit case.

## Scope

Owns: workflow-isolation.
Touches shared: workflow agent working directory and cleanup. 47 to 51 change 44’s `agent()` host callback. Land one change at a time and rebase after each landing.
Out of scope: actual remote execution and F10 worktree hook events.

## Open questions

None.
