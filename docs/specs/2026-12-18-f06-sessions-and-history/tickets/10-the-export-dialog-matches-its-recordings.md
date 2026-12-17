---
id: f06-sessions-and-history/10
type: story
title: "The export dialog matches its recordings"
status: ready-for-agent
blocked_by: []
covers: [R19]
areas: [sessions/export-dialog]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 10: The export dialog matches its recordings

## Outcome

`/export` equals the recordings for an empty file name, the wrapped command row and the clipboard choice. Demo path: run `/export`, press Enter on an empty name, and compare with the fixtures.

## Why

Enter on an empty file name, the wrapped command row and the clipboard choice are compared by no test. Spec: f06-sessions-and-history R19.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because 43 builds on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 `tests/fixtures/sessions/export-dialog-empty-filename-120x40.json` and `tests/fixtures/sessions/export-wrap-and-wire-120x40.json` exist and name the reference build. Verify: manual: the fixtures exist.
- [ ] AC2 Given the dialog with an empty file name, when Enter is pressed, then the grid equals the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC3 Given a long command row and the clipboard choice, when the dialog is drawn and the choice made, then the grid and the clipboard bytes equal the recording. Verify: a test at the shell seam compares the fixture.
- [ ] AC4 The ledger row of R19 in `ledger.md` has the state `delivered` with the new tests as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

The shell at AS2 of the root spec: a pseudo-console at 120x40, keys in, the cell grid and the Session journal out, against the mock Provider.

## Scope

Owns: sessions/export-dialog.
Touches shared: none.
Out of scope: the keys that drive the pickers and selectors (F02), the records on stdout (F01) and the other rows of this family.

## Open questions

None.
