---
id: f02-terminal-interaction/38
type: story
title: "The question dialog pages through its questions"
status: ready-for-agent
blocked_by: []
covers: [R65]
areas: [screen/question-dialog]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 38: The question dialog pages through its questions

## Outcome

The question dialog of the AskUserQuestion tool pages through its questions, takes single and multiple choices and free text, and ends with a review step. Demo path: Run a tool call that asks two questions and answer with a single choice, multiple choices and free text.

## Why

R65 is partial: the preview-format variable is not read. The AskUserQuestion tool is F08's. Spec: f02-terminal-interaction R65.

## Interfaces

Consumes (exists at this ticket's base):
- The code and tests of the executable as they stand (existing).
Produces (exact, because other tickets build on it):
- Nothing that another ticket builds on.

## Acceptance criteria

- [ ] AC1 R65: The question dialog of the AskUserQuestion tool pages through its questions, takes single and multiple choices and free text, and ends with a review step. Verify: a test at the AS2 seam compares the recordings the ledger row names and the new ones, at 120x40 and 80x24.
- [ ] AC2 The ledger row of R65 in `ledger.md` has the state `delivered` with the new test as proof and no gap. Verify: `make docs-check` prints no failure for the family folder's ledger.

## Test seam

AS2 of the root spec: keys, paste, resize and controlled stream ticks, observed through terminal cells, the cursor, scrollback and the restored shell, on conhost under `tools/conpty-capture/` (ADR 0001). Settings and files a key or command writes are also observed at AS4, through the profile after exit.

## Scope

Owns: screen/question-dialog.
Touches shared: none.
Out of scope: The AskUserQuestion tool (F08).

## Open questions

None.
