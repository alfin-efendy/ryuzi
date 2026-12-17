---
id: f09-settings-and-policy/22
type: story
title: "The Workspace tab of /permissions adds and removes folders as recorded"
status: ready-for-agent
blocked_by: []
covers: [R44]
areas: [directories/workspace-tab]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 22: The Workspace tab of /permissions adds and removes folders as recorded

## Outcome

The Workspace tab adds a folder for the Session, removes one, and refuses an empty path as the recordings show. Demo path: use the tab and compare each frame.

## Why

`permissions-add-dir-empty-enter-120x40.json` and `add-dir-form-enter-120x40.json` are compared by no test. Spec: f09-settings-and-policy R44.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the Workspace tab, when a folder is added, removed or an empty path is entered, then each frame equals `tests/fixtures/settings/permissions-add-dir-empty-enter-120x40.json` and `tests/fixtures/settings/add-dir-form-enter-120x40.json`. Verify: a test at the shell seam compares the fixtures.
- [ ] AC2 The ledger row of R44 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out.

## Scope

Owns: directories/workspace-tab.
Touches shared: none.
Out of scope: `/add-dir` (21).

## Open questions

None.
