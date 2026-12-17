---
id: f02-terminal-interaction/33
type: story
title: "/color sets the prompt bar colour"
status: ready-for-agent
blocked_by: []
covers: [R31]
areas: [screen/prompt-bar-colour]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 33: /color sets the prompt bar colour

## Outcome

`/color` sets the prompt bar colour for the Session. Demo path: Run `/color` with a colour and see the prompt bar change.

## Why

R31 is partial: Enter on `/color` sets no prompt bar colour. Spec: f02-terminal-interaction R31.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R31: `/color` sets the prompt bar colour for the Session. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R31 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/prompt-bar-colour.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
