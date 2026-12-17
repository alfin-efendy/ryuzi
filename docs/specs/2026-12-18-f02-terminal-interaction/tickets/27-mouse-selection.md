---
id: f02-terminal-interaction/27
type: story
title: "The mouse selects and copies text in the fullscreen renderer"
status: ready-for-agent
blocked_by: []
covers: [R22]
areas: [screen/mouse-selection]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 27: The mouse selects and copies text in the fullscreen renderer

## Outcome

In the fullscreen renderer the mouse selects text, the selection extends with Shift and the arrow keys and is copied, and the mouse variables turn mouse reporting or clicks off. Demo path: Select text with the mouse, extend it with Shift and the arrow keys, copy it, and set each mouse variable.

## Why

R22 is unmeasured: nothing records mouse selection, and Ryuzi has none. The clipboard commands are F13's. Spec: f02-terminal-interaction R22.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R22 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R22: In the fullscreen renderer the mouse selects text, the selection extends with Shift and the arrow keys and is copied, and the mouse variables turn mouse reporting or clicks off. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 The ledger row of R22 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/mouse-selection.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
