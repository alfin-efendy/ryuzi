---
id: f06-sessions-and-history/19
type: story
title: "Permission modes and the task list after a reopen"
status: ready-for-agent
blocked_by: []
covers: [R39, R40]
areas: [sessions/reopen-state]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 19: Permission modes and the task list after a reopen

## Outcome

A reopened Session starts in the permission mode the reference picks, and its task list survives a resume, is separate in a second Session and is handled by `/clear` as recorded. Demo path: reopen after each case and compare with the fixtures.

## Why

The modes after print Turns, plan dialog choices and write choices are compared by no test, and nothing records which task list survives a resume, a second Session and `/clear`. Spec: f06-sessions-and-history R39, R40.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The task list across a resume, a second Session and `/clear` is recorded as a fixture, beside the four existing mode fixtures (`tests/fixtures/sessions/resume-mode-after-print-120x40.json`, `resume-mode-after-plan-dialog-120x40.json`, `resume-mode-after-write-120x40.json`, `resume-permission-modes-120x40.json`). Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given a Session after print Turns, a plan dialog choice or a write choice, when it is reopened, then the mode shown equals each recording. Verify: a test at the shell seam compares the four fixtures.
- [ ] AC3 Given a Session with a task list, when it is resumed, a second Session starts and `/clear` runs, then the list shown equals the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger rows of R39, R40 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/reopen-state.
Touches shared: the task tools of F08.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
