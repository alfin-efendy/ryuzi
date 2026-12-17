---
id: f02-terminal-interaction/15
type: story
title: "The renderer variables and /tui follow their recordings"
status: ready-for-agent
blocked_by: []
covers: [R6, R7]
areas: [terminal/renderer-choice]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 15: The renderer variables and /tui follow their recordings

## Outcome

The interactive screen has two renderers: fullscreen (the alternate screen with virtual scrollback, the default) and classic (the main screen), chosen by the `tui` setting and the renderer environment variables. `/tui` names the running renderer; `/tui classic` or `/tui fullscreen` does nothing when that renderer runs, and otherwise saves the choice and relaunches the Session in it at the same terminal size. Demo path: Set each renderer variable, run `/tui`, `/tui classic` and `/tui fullscreen`, and compare the first frame with the recordings.

## Why

R6 is partial: the renderer variables are not read, and the classic cases of `tests/fixtures/terminal/console-mode-classic-80x24.json`, `tests/fixtures/terminal/lone-esc-hold-classic-120x40.json` and `tests/fixtures/terminal/esc-key-pairs-classic-120x40.json` are compared by no test. R7 is partial: `tests/fixtures/terminal/kept-classic-frame-after-tui.json` and `tests/fixtures/terminal/first-key-mode-rewrite-120x40.json` are compared by no test. Spec: f02-terminal-interaction R6, R7.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- What ticket 16 builds on, as this ticket's acceptance criteria state it.

## Acceptance criteria

- [ ] AC1 R6: The interactive screen has two renderers: fullscreen (the alternate screen with virtual scrollback, the default) and classic (the main screen), chosen by the `tui` setting and the renderer environment variables. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 R7: `/tui` names the running renderer; `/tui classic` or `/tui fullscreen` does nothing when that renderer runs, and otherwise saves the choice and relaunches the Session in it at the same terminal size. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 The ledger rows of R6, R7 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/renderer-choice.
Touches shared: none.
Out of scope: The fullscreen offer and the failed-start fallback (16).

## Open questions

None.
