---
id: f02-terminal-interaction/34
type: story
title: "The terminal title follows the Session and a progress bar is written"
status: ready-for-agent
blocked_by: []
covers: [R32, R33]
areas: [terminal/title-and-progress]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 34: The terminal title follows the Session and a progress bar is written

## Outcome

The terminal title shows the product and the Session's topic, follows `/rename` when `terminalTitleFromRename` allows, is cleared at exit and is left alone when the title variable turns it off. `terminalProgressBarEnabled` writes OSC 9;4 progress sequences during long operations. Demo path: Rename the Session and read the title, and set `terminalProgressBarEnabled` and run a long operation.

## Why

R32 is measured: Ryuzi sets a fixed title and clears it at exit, with no topic title, no `/rename` title and no title variable, and no test compares the fixture. R33 is unmeasured: nothing records the progress sequences, and Ryuzi writes none. Spec: f02-terminal-interaction R32, R33.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R33 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R32: The terminal title shows the product and the Session's topic, follows `/rename` when `terminalTitleFromRename` allows, is cleared at exit and is left alone when the title variable turns it off. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 R33: `terminalProgressBarEnabled` writes OSC 9;4 progress sequences during long operations. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R32, R33 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/title-and-progress.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
