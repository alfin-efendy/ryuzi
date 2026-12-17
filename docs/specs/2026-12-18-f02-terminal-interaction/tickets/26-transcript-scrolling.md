---
id: f02-terminal-interaction/26
type: story
title: "The fullscreen transcript scrolls by key and wheel"
status: ready-for-agent
blocked_by: [04]
covers: [R20, R21]
areas: [screen/scrolling]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: The fullscreen transcript scrolls by key and wheel

## Outcome

The fullscreen transcript scrolls by line, half page, page and to either end with the scroll keys and the mouse wheel, follows new output when `autoScrollEnabled` is on, and draws its top row as the reference does when an entry is cut there. The mouse wheel's speed is set by `/scroll-speed` and the scroll-speed variable, and ramps while the wheel turns in quick succession when `wheelScrollAccelerationEnabled` is on. Demo path: Scroll with each scroll key and the wheel, run `/scroll-speed`, and compare the top row with the recordings.

## Why

R20 is partial: row 0 above a permission prompt when a one-row entry's last row is the top row; `tests/fixtures/terminal/scroll-hint-cells-120x40.json` and `tests/fixtures/terminal/scroll-hint-cells-80x24.json` are compared by no test; the Scroll context's other keys and `autoScrollEnabled` are not built. R21 is unmeasured: nothing records the wheel speed; Ryuzi lists `/scroll-speed` and does nothing on Enter. Spec: f02-terminal-interaction R20, R21.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 04 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R21 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R20: The fullscreen transcript scrolls by line, half page, page and to either end with the scroll keys and the mouse wheel, follows new output when `autoScrollEnabled` is on, and draws its top row as the reference does when an entry is cut there. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC3 R21: The mouse wheel's speed is set by `/scroll-speed` and the scroll-speed variable, and ramps while the wheel turns in quick succession when `wheelScrollAccelerationEnabled` is on. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R20, R21 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/scrolling.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
