---
id: f09-settings-and-policy/17
type: story
title: "The /permissions panel navigates and exits as recorded"
status: ready-for-agent
blocked_by: []
covers: [R23]
areas: [permissions/panel-navigation]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 17: The /permissions panel navigates and exits as recorded

## Outcome

`/permissions` navigates, searches and exits as the two recordings show. Demo path: open the panel, move across the tabs, search and leave, and compare each frame.

## Why

`permissions-panel-navigation-120x40.json` and `permissions-panel-exit-resume-120x40.json` are compared by no test. Spec: f09-settings-and-policy R23.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the panel, when keys move across tabs, search and leave, then each frame equals `tests/fixtures/settings/permissions-panel-navigation-120x40.json` and `tests/fixtures/settings/permissions-panel-exit-resume-120x40.json`. Verify: a test at the shell seam compares the fixtures.
- [ ] AC2 The ledger row of R23 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out.

## Scope

Owns: permissions/panel-navigation.
Touches shared: none.
Out of scope: The Recently blocked tab (30).

## Open questions

None.
