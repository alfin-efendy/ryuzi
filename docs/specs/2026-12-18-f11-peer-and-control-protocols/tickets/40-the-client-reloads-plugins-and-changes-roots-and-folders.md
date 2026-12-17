---
id: f11-peer-and-control-protocols/40
type: story
title: "The client reloads plugins and changes roots and folders"
status: ready-for-agent
blocked_by: [02]
covers: [R49]
areas: [control/reload]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 40: The client reloads plugins and changes roots and folders

## Outcome

The client reloads plugins, skills and output styles, adds a working root and changes the working folder over the control protocol. Demo path: write the reload request and read the reply.

## Why

Nothing records the reload, root and folder requests. Spec: f11-peer-and-control-protocols R49.

## Interfaces

Consumes (exists at this ticket's base):
- The control reader and reply writer of ticket 02: one `control_response` per `control_request`, correlated by `request_id`.
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for the reload, `register_repo_root` and working folder requests is recorded as a fixture beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a reload request, then plugins, skills and output styles load again and the reply equals the recording. Verify: a test at AS1 compares the fixture.
- [ ] AC3 Given the root and folder requests, then the working root is added and the folder changes as recorded. Verify: a test at AS1 compares the fixture.
- [ ] AC4 The ledger row of R49 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 of the root spec: print runs with `--input-format stream-json --output-format stream-json --verbose` and the mock Provider, observed through each `control_response`, its `request_id` and the records around it.

## Scope

Owns: control/reload.
Touches shared: none.
Out of scope: what a reload does to plugins and skills (F10).

## Open questions

None.
