---
id: f02-terminal-interaction/24
type: story
title: "The verbose setting and the detailed transcript show everything"
status: ready-for-agent
blocked_by: [04]
covers: [R16, R17, R74]
areas: [screen/detailed-transcript]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 24: The verbose setting and the detailed transcript show everything

## Outcome

The `verbose` setting shows full tool output instead of truncated summaries, and `viewMode` chooses the transcript view a Session starts in. Ctrl+O opens the detailed transcript, which shows everything (Ctrl+E) and closes on Esc, q or Ctrl+C while keeping the draft. Demo path: Set `verbose`, press Ctrl+O and Ctrl+E, and leave with Esc, q and Ctrl+C.

## Why

R16 is unmeasured: nothing records `verbose` or `viewMode` on the screen, and Ryuzi reads neither. R17 is partial: Ctrl+E (show all) and the Transcript context's other keys are not built or measured. Spec: f02-terminal-interaction R16, R17, R74.

## Interfaces

Consumes (exists at this ticket's base):
- The result of ticket 04 of this set, at this ticket's base.
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 The reference's behaviour for R16 is recorded as a fixture under `tests/fixtures/terminal/` beside the existing ones, by the measuring rules of `AGENTS.md`. Verify: manual: the fixture exists, and the pull request names the recording steps and the reference build used.
- [ ] AC2 R16: The `verbose` setting shows full tool output instead of truncated summaries, and `viewMode` chooses the transcript view a Session starts in. Verify: a test at the AS2 seam compares the new recording, at 120x40 and 80x24.
- [ ] AC3 R17: Ctrl+O opens the detailed transcript, which shows everything (Ctrl+E) and closes on Esc, q or Ctrl+C while keeping the draft. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC4 The ledger rows of R16, R17 in `ledger.md` have the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.
- [ ] AC5 R74: On a wide screen a diff sidebar opens beside the transcript, and `diffSidebarOpen` keeps whether the user left it open or closed. Verify: a test at the family's acceptance seam compares a new recording of the reference, and the ledger row of R74 names that test as its proof.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/detailed-transcript.
Touches shared: none.
Out of scope: the rows of other tickets of this set.

## Open questions

None.
