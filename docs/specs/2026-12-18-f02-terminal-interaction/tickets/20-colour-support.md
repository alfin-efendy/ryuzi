---
id: f02-terminal-interaction/20
type: story
title: "Colours follow the terminal's support and the colour variables"
status: ready-for-agent
blocked_by: []
covers: [R5]
areas: [theme/colour-support]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 20: Colours follow the terminal's support and the colour variables

## Outcome

The colours drawn follow the terminal's colour support and the colour variables (`NO_COLOR`, `FORCE_COLOR`, `COLORTERM`, `COLORFGBG`, the tmux true-colour and strikethrough overrides). Demo path: Start with `NO_COLOR`, `FORCE_COLOR`, `COLORTERM` and `COLORFGBG` set and compare the colours drawn.

## Why

R5 is unmeasured: nothing records the colour variables, and Ryuzi reads none of them. Spec: f02-terminal-interaction R5.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R5 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R5: The colours drawn follow the terminal's colour support and the colour variables (`NO_COLOR`, `FORCE_COLOR`, `COLORTERM`, `COLORFGBG`, the tmux true-colour and strikethrough overrides). Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 The ledger row of R5 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: theme/colour-support.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
