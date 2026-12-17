---
id: f11-peer-and-control-protocols/33
type: story
title: "interrupt stops the running Turn"
status: ready-for-agent
blocked_by: [02]
covers: [R42]
areas: [control/interrupt]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: interrupt stops the running Turn

## Outcome

`interrupt` stops the running Turn, idle or during a stream, and the run goes on with the next user record. Demo path: hold a reply mid-stream, write `interrupt` and then a user record.

## Why

There is no `interrupt` over the control protocol. Spec: f11-peer-and-control-protocols R42.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for `interrupt` while idle and during a held stream is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a Turn whose reply is held mid-stream, when the client writes `interrupt`, then the Turn ends once, the `control_response` names the request, and the next user record starts a new Turn. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `interrupt` while idle, then the reply equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R42 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/interrupt.
Touches shared: none.
Out of scope: Escape in the shell (F02).

## Open questions

None.
