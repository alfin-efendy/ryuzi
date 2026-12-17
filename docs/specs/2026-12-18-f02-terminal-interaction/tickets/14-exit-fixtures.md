---
id: f02-terminal-interaction/14
type: story
title: "The exit and kill recordings are compared"
status: ready-for-agent
blocked_by: []
covers: [R59, R61]
areas: [terminal/exit-and-restore]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 14: The exit and kill recordings are compared

## Outcome

Ctrl+C or Ctrl+D pressed twice within the window exits, the first press shows `Press Ctrl-C again to exit` until it expires, and Esc after an armed exit acts on the draft. Exit, an error and a forced kill leave the terminal usable: the console modes and the cursor are restored, the title is cleared, the alternate screen is left and the shell's scrollback is kept. Demo path: Press Ctrl+C twice, Esc after an armed exit, and kill a fullscreen launch, and compare the cells and the console modes with the recordings.

## Why

R59 is partial: `tests/fixtures/terminal/ctrlc-window-120x40.json` and `tests/fixtures/terminal/esc-window-ctrlc-classic-120x40.json` are compared by no test. R61 is partial: `tests/fixtures/terminal/boot-check-classic-settings.json` and `tests/fixtures/terminal/forced-kill-mid-frame.json` are compared by no test. Spec: f02-terminal-interaction R59, R61.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R59: Ctrl+C or Ctrl+D pressed twice within the window exits, the first press shows `Press Ctrl-C again to exit` until it expires, and Esc after an armed exit acts on the draft. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 R61: Exit, an error and a forced kill leave the terminal usable: the console modes and the cursor are restored, the title is cleared, the alternate screen is left and the shell's scrollback is kept. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 The ledger rows of R59, R61 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/exit-and-restore.
Touches shared: none.
Out of scope: The forced-kill fallback (16).

## Open questions

None.
