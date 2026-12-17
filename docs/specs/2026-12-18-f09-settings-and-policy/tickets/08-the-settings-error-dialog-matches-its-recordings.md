---
id: f09-settings-and-policy/08
type: story
title: "The Settings Error dialog matches its recordings"
status: ready-for-agent
blocked_by: []
covers: [R12]
areas: [settings/errors-dialog]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 08: The Settings Error dialog matches its recordings

## Outcome

The Settings Error dialog draws and acts as the three recordings of it show, at 120x40. Demo path: start the shell with an invalid project file and compare each screen with the recordings.

## Why

The fixtures `settings-error-digits-120x40.json`, `settings-schema-error-dialog.json` and `dialog-wide-settings-120x40.json` are compared by no test. Spec: f09-settings-and-policy R12.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces:
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given the shell started with an invalid settings file, when the dialog is open, then each frame equals the recording, and the digit choices act as Fix, Exit and Continue. Verify: a test at the shell seam compares `tests/fixtures/terminal/settings-error-digits-120x40.json` and `tests/fixtures/terminal/settings-schema-error-dialog.json`.
- [ ] AC2 Given a long file path or a wide terminal, then the dialog wraps as `tests/fixtures/terminal/dialog-wide-settings-120x40.json` records. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 The ledger row of R12 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: the shell in a pseudo-console at 120x40 on conhost, with keys in and the cell grid out.

## Scope

Owns: settings/errors-dialog.
Touches shared: none.
Out of scope: The print notice (07).

## Open questions

None.
