---
id: f02-terminal-interaction/169
type: story
title: "A diff marks a file without a last line end and wraps its long lines"
status: ready-for-agent
blocked_by: []
covers: [R4, R17]
areas: [screen/diff-rows]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 169: A diff marks a file without a last line end and wraps its long lines

## Outcome

An Edit of a file whose last line has no line end shows `\ No newline at end of file`, a Write of nothing says what the reference says, and a long line of a diff wraps instead of leaving the screen. Demo path: let the Model edit the last line of a file without a line end.

## Why

Three differences stand in the ledger. `tests/fixtures/terminal/reopened-refused-edits-120x100.json` (`unended`) records the row in every diff. `tests/fixtures/terminal/reopened-agents-and-writes-120x100.json` (`writes`) records `Wrote 1 line to made.txt` and `1 (No content)` for an empty Write, where Ryuzi says `Wrote 0 lines`. And the reference wraps a long Edit line (`me` in its diff renderer), where Ryuzi cuts it at the edge of the screen. Spec: f02-terminal-interaction R4, R17.

## Interfaces

Consumes (exists at this ticket's base):
- The rows of a change in the transcript, in the detailed transcript and in a permission prompt (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when an Edit adds, changes and removes the last line of a file without a line end, when a Write makes an empty file and overwrites one with nothing, and when an Edit changes a line of 300 cells, with wide characters and with highlighting off, in the transcript, in Ctrl+O, in the prompt, in `/diff` and in classic, then the rows with their gutters and colours are recorded. Verify: the new fixture tests/fixtures/terminal/diff-rows-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each file without a last line end, then the row stands where the recording has it, in each of the places. Verify: a test at the terminal seam compares the fixture and the case `unended`.
- [ ] AC3 Given the empty Write, then its rows equal the recording. Verify: the same test and the case `writes`.
- [ ] AC4 Given the long line, then it wraps with the recorded gutter, and the cut mark of a line past 2,000 units is in view. A copy joins its rows. Verify: the same test.
- [ ] AC5 The ledger rows of R4 and R17 cite the fixture and tests and lose these parts of their gaps. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/diff-rows.
Touches shared: none.
Out of scope: the colours of a prompt's diff (141) and what is written to the file (F08).

## Open questions

None.
