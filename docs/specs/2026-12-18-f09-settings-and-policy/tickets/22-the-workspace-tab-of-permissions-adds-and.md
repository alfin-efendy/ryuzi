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

In the Add directory form of the Workspace tab, and in the form that `/add-dir` opens without an argument, Enter with an empty path keeps the form open, adds nothing and shows `✘ Give a directory path.` as the recordings show. Demo path: run `/permissions`, open the Workspace tab, choose Add directory, press Enter with nothing typed, and compare the frame with the recording. Then do the same in `/add-dir`.

## Why

`permissions-add-dir-empty-enter-120x40.json` and `add-dir-form-enter-120x40.json` record Enter with an empty path in the Add directory form, and no test compares them. Ryuzi's form ignores that Enter, so the message of the recordings is missing. Adding and removing a folder are already compared against `permissions-panel-flows-120x40.json`. Spec: f09-settings-and-policy R44.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the Workspace tab of `/permissions` with the Add directory form open and the path input empty, when Enter is pressed, then the form stays open, the input line moves up one row, row 37 reads `  ✘ Give a directory path.`, and rows 30 to 39 equal `screens.afterEmptyEnter` of `tests/fixtures/settings/permissions-add-dir-empty-enter-120x40.json`, with the product name in the description row substituted (ADR 0003). No directory is added, no settings file or workspace file changes, and no request is sent. Verify: a test at the shell seam compares the fixture.
- [ ] AC2 Given `/add-dir` without an argument and the path input empty, when Enter is pressed, then the `after-enter` rows of `tests/fixtures/settings/add-dir-form-enter-120x40.json` appear (title on row 31, label on row 35, input on row 36, `  ✘ Give a directory path.` on row 37, footer on row 39), with the product name substituted. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 The ledger row of R44 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out. Guard, not a criterion: the existing test `the_workspace_tab_adds_and_removes_a_folder_for_the_session` and the other Workspace tab tests keep passing.

## Edge cases to pin

- The recordings cover only Enter with an empty input. Typing a path, Esc and path completion in this form are not covered by them and are not changed here.

## Scope

Owns: directories/workspace-tab.
Touches shared: none.
Out of scope: the rest of `/add-dir` (21).

## Open questions

None.
