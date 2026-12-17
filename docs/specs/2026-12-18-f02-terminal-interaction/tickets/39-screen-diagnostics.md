---
id: f02-terminal-interaction/39
type: story
title: "The screen diagnostic variables log frame timing and record the terminal"
status: ready-for-agent
blocked_by: []
covers: [R66]
areas: [terminal/diagnostics]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 39: The screen diagnostic variables log frame timing and record the terminal

## Outcome

The screen diagnostic variables log frame timing, flash repaints, record the terminal and exit after the first frame. Demo path: Set each diagnostic variable and read what is logged.

## Why

R66 is unmeasured: nothing records the screen diagnostics, and Ryuzi has none. Spec: f02-terminal-interaction R66.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R66 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R66: The screen diagnostic variables log frame timing, flash repaints, record the terminal and exit after the first frame. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 The ledger row of R66 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/diagnostics.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
