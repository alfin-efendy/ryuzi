---
id: f11-peer-and-control-protocols/41
type: story
title: "The client drives the Session over the control protocol"
status: ready-for-agent
blocked_by: [02]
covers: [R50]
areas: [control/session]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 41: The client drives the Session over the control protocol

## Outcome

The client renames the Session or asks for a title, rewinds files, seeds the read state, asks a side question, asks for file suggestions, context use, cost and usage, edits or drops a queued message, and ends the Session. Demo path: write a rename request and a context-use request.

## Why

Nothing records the Session requests. Spec: f11-peer-and-control-protocols R50.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for each Session request: rename, title, `rewind_files`, read-state seed, side question, file suggestions, context use, cost, usage, queued-message edit and drop, and end is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given each request, then its reply equals the recording and carries the request's `request_id`. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given `rewind_files` with `dry_run`, then no file changes. Verify: a test at AS1 reads the files after the run.
- [ ] AC4 Given an end request, then the Session ends as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC5 The ledger row of R50 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/session.
Touches shared: none.
Out of scope: the effect of each request, which stays with F06, F07 and F05.

## Open questions

None.
