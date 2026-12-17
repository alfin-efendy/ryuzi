---
id: f11-peer-and-control-protocols/42
type: story
title: "The client controls tasks over the control protocol"
status: ready-for-agent
blocked_by: [02]
covers: [R51]
areas: [control/tasks]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 42: The client controls tasks over the control protocol

## Outcome

The client stops a task, reads its output, sends running work to the background and starts a shell task over the control protocol. Demo path: start a shell task and read its output through the request.

## Why

Nothing records the task requests. Spec: f11-peer-and-control-protocols R51.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `stop_task`, the output read, the background request and the shell task start is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each request, then its reply equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given an unknown `task_id`, then the reply is the recorded error. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R51 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/tasks.
Touches shared: none.
Out of scope: what a task is (F12).

## Open questions

None.
