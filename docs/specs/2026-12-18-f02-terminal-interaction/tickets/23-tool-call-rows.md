---
id: f02-terminal-interaction/23
type: story
title: "A tool call row wider than the screen wraps as the reference wraps it"
status: ready-for-agent
blocked_by: []
covers: [R15]
areas: [screen/tool-call-rows]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 23: A tool call row wider than the screen wraps as the reference wraps it

## Outcome

A tool call is drawn as its call row and an indented result row, and a call row wider than the screen wraps as the reference wraps it. Demo path: Run a Bash call wider than 80 columns and compare its call row with the recording.

## Why

R15 is partial: a Bash call row wider than the screen is clipped at the screen's edge where the reference wraps it (the old parity check of 2026-12-13). Spec: f02-terminal-interaction R15.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R15: A tool call is drawn as its call row and an indented result row, and a call row wider than the screen wraps as the reference wraps it. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R15 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/tool-call-rows.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
