---
id: f02-terminal-interaction/175
type: story
title: "Six small differences of the screen are gone"
status: ready-for-agent
blocked_by: []
covers: [R6, R21, R78, R80]
areas: [screen/small-differences]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 175: Six small differences of the screen are gone

## Outcome

The rows that the ledger names as small, unbuilt differences equal the reference. Demo path: open `/scroll-speed`, click the right arrow of its slider and see the speed change.

## Why

Each of these stands in a ledger gap without a ticket. They are low on their own, so one ticket takes them. Spec: f02-terminal-interaction R6, R21, R78, R80.

## Interfaces

Consumes (exists at this ticket's base):
- `/scroll-speed`, the own colours of a command's output, the prompt cleaning and the notices (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, when the slider of `/scroll-speed` is clicked on its arrows and its track and the pointer rests on it, when `/scroll-speed` opens in an editor's terminal, when a Grep result, a tool server's result and a rejected change hold colour sequences with overline, bold and blink, when a short paste with an invisible character is sent, and after `/tui fullscreen`, then the cells, the notices and the requests are recorded. Verify: the new fixture tests/fixtures/terminal/small-differences-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given the slider, then clicks, hover, colours and the Editor row equal the recording. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given the results with colour sequences, then their cells equal the recording, overline included, and no sequence reaches the terminal that `tests/fixtures/terminal/control-characters-120x40.json` forbids. Verify: the same test.
- [ ] AC4 Given the short paste, then the notice and the cleaned text equal the recording. Verify: the same test reads the request.
- [ ] AC5 Given the notice of `/tui fullscreen`, then two blank rows stand under it, and Page Up measures the frame as recorded. Verify: the same test.
- [ ] AC6 Given a terminal that answers XTVERSION with `xterm.js`, then the wheel, the right click and a modified click act as in VS Code's terminal (chunk-jejvrp4j.js). Given no answer, then no text is typed and nothing waits. Verify: a test that writes the answer.
- [ ] AC7 The ledger rows of R6, R21, R78 and R80 cite the fixture and tests and lose these parts of their gaps. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: screen/small-differences.
Touches shared: none.
Out of scope: the wheel's acceleration in terminals of other platforms (163).

## Open questions

None.
