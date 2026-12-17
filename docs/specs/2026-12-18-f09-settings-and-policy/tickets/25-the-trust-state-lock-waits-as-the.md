---
id: f09-settings-and-policy/25
type: story
title: "The trust state lock waits as the lock-wait variable allows"
status: ready-for-agent
blocked_by: []
covers: [R35]
areas: [trust/lock-wait]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 25: The trust state lock waits as the lock-wait variable allows

## Outcome

The lock beside the state file waits as the lock-wait variable allows. Demo path: hold the lock and grant trust with several values of the variable and compare the wait with the recording.

## Why

Ryuzi reads no lock-wait variable, and nothing records the reference's wait. Spec: f09-settings-and-policy R35.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's lock wait with several values of the variable are recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a held lock and the variable set, when trust is granted, then the wait and its end equal the recording. Verify: a test at the file seam compares the fixture.
- [ ] AC3 The ledger row of R35 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS4 of the root spec: a temporary profile and workspace, observed through the files written.

## Scope

Owns: trust/lock-wait.
Touches shared: none.
Out of scope: The concurrent grant itself, which is delivered.

## Open questions

None.
