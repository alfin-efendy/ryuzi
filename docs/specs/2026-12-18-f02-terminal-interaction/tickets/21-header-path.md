---
id: f02-terminal-interaction/21
type: story
title: "The header path matches its recordings"
status: ready-for-agent
blocked_by: []
covers: [R10, R11]
areas: [screen/header]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 21: The header path matches its recordings

## Outcome

The header draws the mark, the product and version, the Model and the workspace path, cuts the path by grapheme and cell, wraps beside the mark below 40 columns, and hides the path when asked. The rows below a header path of combining marks keep the reference's placement. Demo path: Start in a workspace with a long path, a combining-mark path and the hide-path variable, and compare the header with the recordings.

## Why

R10 is partial: `tests/fixtures/terminal/classic-header-path.json` is compared by no test, and the hide-path variable is not read. R11 is partial: `tests/fixtures/terminal/header-combining-footer-row-120x40.json` is compared by no test, and the Windows Terminal measurement that decides ADR 0051 again is not taken. Spec: f02-terminal-interaction R10, R11.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R10: The header draws the mark, the product and version, the Model and the workspace path, cuts the path by grapheme and cell, wraps beside the mark below 40 columns, and hides the path when asked. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 R11: The rows below a header path of combining marks keep the reference's placement. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 The ledger rows of R10, R11 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/header.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
