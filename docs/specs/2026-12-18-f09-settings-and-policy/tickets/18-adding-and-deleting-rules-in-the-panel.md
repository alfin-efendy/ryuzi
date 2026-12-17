---
id: f09-settings-and-policy/18
type: story
title: "Adding and deleting rules in the panel follow the recordings"
status: ready-for-agent
blocked_by: []
covers: [R24, R25]
areas: [permissions/panel-edit]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 18: Adding and deleting rules in the panel follow the recordings

## Outcome

The panel asks where to save a rule (also by digit), warns as recorded, and a deleted command-line rule is not run instead of asking. Demo path: add and delete rules in each destination and compare each frame and file.

## Why

The digit choices and the failed save are compared by no test, and one test is ignored because the Turn after deleting a command-line rule runs the command instead of asking. Spec: f09-settings-and-policy R24, R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the destination question, when a digit is pressed, then the rule is written to that file only and the frames equal `tests/fixtures/settings/permissions-destination-digits-120x40.json`. Verify: a test at the shell seam compares the fixture.
- [ ] AC2 Given a save that fails, when the panel is left, then the warning equals `tests/fixtures/settings/permissions-panel-save-failure-120x40.json` and the rule applies for the Session. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given a command-line rule deleted in the panel, when the next Turn calls the command, then it asks. Verify: the ignored test `apps/cli/src/adapters/input/tui/tests/panel.rs::a_rule_deleted_in_the_panel_leaves_its_file_and_the_session` is enabled and passes.
- [ ] AC4 The ledger rows of R24, R25 in `ledger.md` have the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out.

## Scope

Owns: permissions/panel-edit.
Touches shared: none.
Out of scope: The panel's navigation (17).

## Open questions

None.
