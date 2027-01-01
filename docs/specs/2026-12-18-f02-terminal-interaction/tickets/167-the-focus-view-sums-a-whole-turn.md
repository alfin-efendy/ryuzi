---
id: f02-terminal-interaction/167
type: story
title: "The focus view shows one summary for a whole Turn"
status: ready-for-agent
blocked_by: []
covers: [R18]
areas: [screen/focus-summary]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 167: The focus view shows one summary for a whole Turn

## Outcome

Under `/focus` a Turn has one summary row, also when the Model wrote text between its calls. Demo path: with `/focus` on, let a Turn read a file, say a sentence, read another file and answer. One row counts both reads.

## Why

`tests/fixtures/terminal/thinking-with-calls-120x40.json` (`focus-worded`) records one summary for the Turn, and in Ryuzi text between the calls parts it. The ledger names two more differences: the colours of the summary's counts are not drawn, and the completion row names the hidden messages after the running work, where the source names them before it. Spec: f02-terminal-interaction R18.

## Interfaces

Consumes (exists at this ticket's base):
- The focus view's summary with its counts (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the case `focus-worded` of `tests/fixtures/terminal/thinking-with-calls-120x40.json`, when it is replayed, then one summary stands for the Turn in the recorded row, and the texts between the calls are hidden or shown as recorded. Verify: a test at the terminal seam compares the case.
- [ ] AC2 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when a Turn under `/focus` holds a failed read, a Write, an Edit, a Bash command and a call of a tool server with text between them, and when a background command still runs at its end, then the cells with their colours and the completion row are recorded, live, reopened and with the summary opened by a click. Verify: the new fixture tests/fixtures/terminal/focus-whole-turn-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC3 Given the cases of AC2, then the cells, the colours and the order of the completion row equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC4 Without `/focus` the transcript stays as it is. Verify: the existing tests pass.
- [ ] AC5 The ledger row of R18 cites the fixture and tests and loses these parts of its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/focus-summary.
Touches shared: none.
Out of scope: grouping outside the focus view (168).

## Open questions

None.
