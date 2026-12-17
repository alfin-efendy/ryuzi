---
id: f02-terminal-interaction/12
type: story
title: "Enter queues a draft while a Turn runs and Ctrl+X Enter sends it at once"
status: ready-for-agent
blocked_by: [03]
covers: [R55]
areas: [composer/queued-messages]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 12: Enter queues a draft while a Turn runs and Ctrl+X Enter sends it at once

## Outcome

While a Turn runs, Enter queues the draft, Up edits the queued messages, and Ctrl+X Enter and Ctrl+X Ctrl+S queue or send at once. Demo path: While a Turn runs, press Enter, Up, Ctrl+X Enter and Ctrl+X Ctrl+S and compare each with its recording.

## Why

R55 is partial: Ctrl+X Enter is not built, and `tests/fixtures/terminal/queued-prompt-120x40.json` is compared by no test. Spec: f02-terminal-interaction R55.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 03 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R55: While a Turn runs, Enter queues the draft, Up edits the queued messages, and Ctrl+X Enter and Ctrl+X Ctrl+S queue or send at once. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R55 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: composer/queued-messages.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
