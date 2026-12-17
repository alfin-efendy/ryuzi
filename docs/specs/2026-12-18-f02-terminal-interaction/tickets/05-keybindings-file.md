---
id: f02-terminal-interaction/05
type: story
title: "The keybindings file rebinds, unbinds and chords actions"
status: ready-for-agent
blocked_by: [03]
covers: [R58]
areas: [input/keybindings-file]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 05: The keybindings file rebinds, unbinds and chords actions

## Outcome

`/keybindings` creates and opens the user's keybindings file, whose blocks rebind, unbind (`null`) and chord actions per context, with a 3-second chord timeout, diagnostics for invalid entries and Ctrl+C and Ctrl+D kept. Demo path: Run `/keybindings`, add a rebinding, an unbinding and a chord to the file it opens, and press the keys.

## Why

R58 is measured: Ryuzi reads no keybindings file and does nothing on `/keybindings`. Spec: f02-terminal-interaction R58.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 03 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R58: `/keybindings` creates and opens the user's keybindings file, whose blocks rebind, unbind (`null`) and chord actions per context, with a 3-second chord timeout, diagnostics for invalid entries and Ctrl+C and Ctrl+D kept. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R58 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: input/keybindings-file.
Touches shared: none.
Out of scope: The default keys (03, 04).

## Hints (may be stale)

The recording is tests/fixtures/terminal/composer-tasks-key-and-keybindings-120x40.json.

## Open questions

None.
