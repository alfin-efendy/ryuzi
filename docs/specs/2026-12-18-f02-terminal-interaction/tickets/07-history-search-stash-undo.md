---
id: f02-terminal-interaction/07
type: story
title: "The composer searches the history, stashes the draft and undoes edits"
status: ready-for-agent
blocked_by: [03]
covers: [R45, R46, R47]
areas: [composer/history-stash-undo]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 07: The composer searches the history, stashes the draft and undoes edits

## Outcome

Ctrl+R opens a search over the prompt history that filters as the user types, cycles matches and scope, and accepts, runs or cancels the match. Ctrl+S stashes the draft and brings it back after the next submit. Ctrl+_ undoes the draft's edits one step at a time. Demo path: Press Ctrl+R and a word of an earlier prompt, Ctrl+S before a submit, and Ctrl+_ after typing, and compare each with its recording.

## Why

R45 is measured: Ryuzi has no history search. R46 is measured: Ryuzi has no draft stash. R47 is measured: Ryuzi has no undo. Spec: f02-terminal-interaction R45, R46, R47.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 03 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R45: Ctrl+R opens a search over the prompt history that filters as the user types, cycles matches and scope, and accepts, runs or cancels the match. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 R46: Ctrl+S stashes the draft and brings it back after the next submit. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 R47: Ctrl+_ undoes the draft's edits one step at a time. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R45, R46, R47 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: composer/history-stash-undo.
Touches shared: none.
Out of scope: Up and Down through the history (delivered) and the queued messages (12).

## Open questions

None.
