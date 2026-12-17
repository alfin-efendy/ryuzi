---
id: f02-terminal-interaction/28
type: story
title: "Messages are stamped and animations can be reduced"
status: ready-for-agent
blocked_by: []
covers: [R23, R25]
areas: [screen/timestamps-and-motion]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 28: Messages are stamped and animations can be reduced

## Outcome

`showMessageTimestamps` stamps each message with its arrival time, written in `timeFormat` and `timeZone`. `prefersReducedMotion` reduces or turns off the animations (the spinner shimmer and flashes). Demo path: Set `showMessageTimestamps`, `timeFormat`, `timeZone` and `prefersReducedMotion` and compare the screen.

## Why

R23 is unmeasured: nothing records message timestamps, and Ryuzi has none. R25 is unmeasured: nothing records reduced motion, and Ryuzi does not read `prefersReducedMotion`. Spec: f02-terminal-interaction R23, R25.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R23, R25 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R23: `showMessageTimestamps` stamps each message with its arrival time, written in `timeFormat` and `timeZone`. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R25: `prefersReducedMotion` reduces or turns off the animations (the spinner shimmer and flashes). Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R23, R25 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/timestamps-and-motion.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
