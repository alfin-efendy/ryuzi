---
id: f08-actions-and-tools/14
type: story
title: "Plan mode matches its recordings, plan files and options"
status: ready-for-agent
blocked_by: []
covers: [R26, R27, R28]
areas: [plan-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: Plan mode matches its recordings, plan files and options

## Outcome

The "Ready to code?" dialog matches its recordings and `showClearContextOnPlanAccept`, plan files go under `plansDirectory` where it is set, and `--plan-mode-instructions`, `--plan-mode-required` and the plan variables act as recorded. Demo path: enter plan mode with each option and compare the dialog, the files and the requests with the recordings.

## Why

`fixtures/authorization/plan-header-restore-120x40.json` is compared by no test, `showClearContextOnPlanAccept` and `plansDirectory` are not measured, and Ryuzi only parses the two plan options. Spec: f08-actions-and-tools R26, R27, R28, with the deviation of ADR 0041.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's `showClearContextOnPlanAccept`, `plansDirectory`, `--plan-mode-instructions`, `--plan-mode-required` and the plan variables is recorded as fixtures, by the measuring rules of `AGENTS.md`. Verify: manual: the fixtures exist, and the pull request names the recording steps and the reference build used.
- [ ] AC2 Given `fixtures/authorization/plan-header-restore-120x40.json`, when its keys are sent, then the cell grid equals the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given `showClearContextOnPlanAccept` and `plansDirectory`, then the dialog and the plan file's name and place equal the recordings. Verify: a test at the shell seam compares the fixtures.
- [ ] AC4 Given `--plan-mode-instructions`, `--plan-mode-required` and each plan variable, then the instructions in the request, the requirement before implementation and the agent counts equal the recordings. Verify: a test at the print seam compares the fixtures.
- [ ] AC5 The ledger rows of R26, R27, R28 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS1 and AS2 of the root spec: print runs against the mock Provider, observed through the result texts, the request bodies and the files left on disk, and the shell in a pseudo-console at 120x40 with keys in and the cell grid out.

## Scope

Owns: plan-mode.
Touches shared: none.
Out of scope: the keybinding actions of the dialog (F02).

## Open questions

None.
