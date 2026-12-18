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

Ctrl+C or Ctrl+D pressed twice within the window exits, the first press shows `Press Ctrl-C again to exit` until it expires, and Esc after an armed exit acts on the draft. Exit, an error and a forced kill leave the terminal usable: the console modes and the cursor are restored, the title is cleared, the alternate screen is left and the shell's scrollback is kept. Demo path: Press Ctrl+C twice at a gap inside the window and at a gap outside it, press Esc after an armed exit in the classic renderer, and kill a fullscreen launch before and after its boot check turns healthy, and compare the cells, the modes and the exit status with the recordings.

## Why

R59 is partial: `tests/fixtures/terminal/ctrlc-window-120x40.json` and `tests/fixtures/terminal/esc-window-ctrlc-classic-120x40.json` are compared by no test. R61 is partial: `tests/fixtures/terminal/boot-check-classic-settings.json` and `tests/fixtures/terminal/forced-kill-mid-frame.json` are compared by no test. The two kill fixtures also record what ticket 16 compares (the pending entry and the strike counts), so this ticket compares only their terminal members and ticket 16 the others. Spec: f02-terminal-interaction R59, R61.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing): the exit window and the hint (`apps/cli/tests/terminal_default_renderer.rs`, `apps/cli/tests/terminal_shell.rs`), the console-mode and forced-kill tests (`apps/cli/tests/terminal_exit.rs`), and the renderer fallback (`crates/ryuzi-engine/src/domain/renderer.rs`).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 Given an idle fullscreen composer, when Ctrl+C is pressed twice at a gap of 700 or 750 ms, then the process exits, and when it is pressed twice at a gap of 850 or 900 ms, then the hint `Press Ctrl-C again to exit` shows, clears, shows again and clears again, and the composer stays live. These are the outcomes `exited` and `twoHints` of `ctrlc-window-120x40.json`, `expected.cases.ctrlc-window-idle.byGap`. The gaps from 780 to 820 ms are not asserted, because the fixture's own runs differ there under load (`ctrlc-window-load`). Verify: a test at the AS2 seam at 120x40 that drives Ryuzi with those gaps and compares the outcome, the rows 35 to 39 and the drawn cursor with the fixture's `liveComposer` and `hint` members.
- [ ] AC2 Given the classic renderer with the draft `ESC_FIRST`, when Esc and then Ctrl+C are pressed about 720 ms apart, then the frame rows, the drawn cursor and the footer at the steps `first-esc`, `after-ctrl-c` and `window-expired` equal `esc-window-ctrlc-classic-120x40.json`, `expected.escThenCtrlC`. Given a new draft `ESC_NEW` and one Esc after that, then the rows and cursor equal `expected.newDraft` at the Esc gap that the fixture's `observed` entry for the same case used. Verify: a test at the AS2 seam at 120x40, classic renderer.
- [ ] AC3 Given a fullscreen launch killed on the content of the reply frame (the line `kill-line-01`), once before the boot check turns healthy and once after it (the boot check turns healthy 10 seconds after the first frame, so the second launch idles 12 seconds before its prompt), then what the process leaves equals the members `exitCode`, `buffer`, `modesLeftSet`, `title`, `mainScreen`, `consoleClose` and `files` of the two kill launches of `forced-kill-mid-frame.json`. Verify: a test at the AS2 seam at 120x40. The fixture's `observed` timings are not compared, and its `leftoversObserved` member is ticket 16's.
- [ ] AC4 Given a launch whose `settings.json` selects the classic renderer, with a fullscreen launch's pending entry behind it, then the rows, the exit status and the absence of both notices equal the members `renderer`, `exit` and `notice` of the launches of `boot-check-classic-settings.json`. The members `profileAfter` and `leftovers` are ticket 16's. Verify: a test at the AS2 seam at 120x40.
- [ ] AC5 The ledger rows of R59 and R61 in `ledger.md` have the state `delivered` with the tests of AC1 to AC4 as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). The settings file and the global state file are also observed at AS4, through the profile after exit. The fixtures of this ticket are at 120x40. The console-mode fixtures at 80x24 (`console-mode-interactive-80x24.json`, `console-mode-ctrld-and-kill-80x24.json`) are already compared by `apps/cli/tests/terminal_exit.rs` and are not part of this ticket.

## Edge cases to pin

- A key gap is measured between the two key reads, not between their writes (`research/interaction-contract.md`, the section of 2026-12-17).
- No Windows Terminal result is claimed: the fixtures are conhost results (ADR 0001).

## Scope

Owns: terminal/exit-and-restore.
Touches shared: none.
Out of scope: the pending entry, the strike counts and the renderer fallback after a kill (16).

## Open questions

None.
