---
id: f02-terminal-interaction/16
type: story
title: "The classic renderer offers fullscreen and a failed start turns it off"
status: ready-for-agent
blocked_by: [15]
covers: [R8, R9]
areas: [terminal/fullscreen-offer]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 16: The classic renderer offers fullscreen and a failed start turns it off

## Outcome

The classic renderer offers a trial of the fullscreen renderer, and remembers the answer across the relaunch it starts. A fullscreen start that dies before it is healthy is recorded, and a second such start turns the fullscreen renderer off for that version, so later launches draw in the classic renderer. Demo path: Start in the classic renderer and see the offer, kill a fullscreen start twice and see the next launch draw in the classic renderer.

## Why

R8 is unmeasured: nothing records the fullscreen offer, and Ryuzi has none. R9 is partial: `tests/fixtures/terminal/forced-kill-mid-frame.json` and `tests/fixtures/terminal/reused-pid-old-pending.json` are compared by no test. Spec: f02-terminal-interaction R8, R9.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 15 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R8 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R8: The classic renderer offers a trial of the fullscreen renderer, and remembers the answer across the relaunch it starts. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R9: A fullscreen start that dies before it is healthy is recorded, and a second such start turns the fullscreen renderer off for that version, so later launches draw in the classic renderer. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R8, R9 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: terminal/fullscreen-offer.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
