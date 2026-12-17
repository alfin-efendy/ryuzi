---
id: f02-terminal-interaction/29
type: story
title: "The spinner row and the completion row match their recordings"
status: ready-for-agent
blocked_by: []
covers: [R24]
areas: [screen/spinner]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 29: The spinner row and the completion row match their recordings

## Outcome

The spinner row shows a verb, its frames, the elapsed time and tips, with the verbs and tips that `spinnerVerbs`, `spinnerTipsEnabled` and `spinnerTipsOverride` set. Demo path: Run a Turn with a permission prompt in it and compare the spinner row and the completion row with the recordings.

## Why

R24 is partial: `fixtures/terminal/turn-spinner-row-120x40.json` is compared by no test, and the spinner verbs and tips settings are not read. The completion row and `showTurnDuration` are f05-turns-and-streaming R2 (product-parity R6). The records the screen also draws are F01's. Spec: f02-terminal-interaction R24.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R24: The spinner row shows a verb, its frames, the elapsed time and tips, with the verbs and tips that `spinnerVerbs`, `spinnerTipsEnabled` and `spinnerTipsOverride` set. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R24 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/spinner.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
