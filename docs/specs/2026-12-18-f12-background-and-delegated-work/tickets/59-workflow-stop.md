---
id: f12-background-and-delegated-work/59
type: story
title: "Stop a workflow and its agents through TaskStop"
status: ready-for-agent
blocked_by: [44]
covers: [R66]
areas: [workflow-stop]
size: S
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 59: Stop a workflow and its agents through TaskStop

## Outcome

A caller can stop a running workflow by Task id. Demo path: stop a run while one agent holds the last slot and another waits.

## Why

Resuming a run must wait for its previous workers to exit. Spec: f12-background-and-delegated-work R66.

## Interfaces

Consumes (exists at this ticket's base):
- `workflow agent calls share a run limit and return their results to the script` (from 44)
- TaskStop lookup and result handling (existing, R29).
Produces (exact, because later tickets and the ledger build on it):
- `TaskStop cancels a local_workflow Task and tracks its workers until exit`

## Acceptance criteria

- [ ] AC1 Use the launch `taskId` to stop the `local_workflow` Task through TaskStop. Return the stopped Task’s id and type using the existing tool result (`chunk-706v46py.js`, `Z$o` call and `task_type`). Verify: an AS3 test loads TaskStop and uses the actual id during a held run. Assert the returned id and type, killed state and absence of a later success notice (`chunk-gwsjqgy4.js`, `o$r`).
- [ ] AC2 Cancel the script and active agents through the launcher handles. Prevent pending calls and retries from starting. Keep exit pending until the associated workers settle (`o$r`, `lNn`, `onAgentController` and `chunk-dy1shxyf.js`, `workflow-abort`). Verify: hold a worker through cancellation and check both sides of exit. Release a late reply and assert no second outcome. A different run continues.
- [ ] AC3 Keep R66 partial. Add 59 and its tests, mark stop and exit read from source and unmeasured, and name any missing F01 Task records. Preserve R29 as a guard. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use a controlled loopback Provider and real generated Task ids in Ryuzi. No comparator recording. The mock’s `__BGID__` recognizes a background command launch only. It cannot insert a workflow Task id into the next reply.

## Scope

Owns: workflow-stop.
Touches shared: TaskStop dispatch and 44’s run controllers.
Out of scope: F01 record shapes, new keybindings and resume validation (54).

## Open questions

None.
