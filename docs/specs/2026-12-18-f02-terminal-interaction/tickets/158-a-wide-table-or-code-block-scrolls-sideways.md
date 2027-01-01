---
id: f02-terminal-interaction/158
type: story
title: "A wide table or code block scrolls sideways"
status: ready-for-agent
blocked_by: []
covers: [R90]
areas: [reply/sideways-scroll]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 158: A wide table or code block scrolls sideways

## Outcome

In fullscreen a table or a code block that is wider than the screen keeps its lines and moves sideways with the mouse. Demo path: ask for a table of ten wide columns, turn the wheel with Shift over it and see the last column.

## Why

The changelog of 2.1.354 says "Added horizontal scrolling with the mouse for wide tables and code blocks in fullscreen, except on third-party providers; set `CLAUDE_CODE_HORIZONTAL_SCROLL=0` to wrap them instead". It replaces the wrapped form, which Ryuzi draws today and keeps for the variable, for the classic renderer and for what the recording still shows wrapped. Ryuzi has it for every Provider (ADR 0106, D34). The risk is medium because a table's rows, a copy and a click all change their cells. Spec: f02-terminal-interaction R90.

## Interfaces

Consumes (exists at this ticket's base):
- The laid rows of a table and a code block, the wheel's reports and the selection (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen on the vendor's own Provider through the loopback mock, when a reply holds a table that is two screens wide, one that fits, one with a cell of 300 characters, a table in a list, a code block with a line of 300 cells, one with wide characters, and a Mermaid drawing, when Shift with the wheel, the horizontal wheel buttons and a drag of the recorded mark are used over and beside them, when a block is scrolled and the window is resized, when a scrolled row is selected and copied, with `CLAUDE_CODE_HORIZONTAL_SCROLL` unset, at `1` (which may turn it on where the reference takes the mock for a third party) and at `0`, then the cells, the marks at the edges and the copied text are recorded. Verify: the new fixture tests/fixtures/terminal/sideways-scroll-120x40.json exists, names the reference build, and `make docs-check` accepts it. If the reference scrolls in no case, the fixture says so, and the ticket is built from the changelog, as ADR 0106 asks: each step of the wheel with Shift, or of the horizontal wheel, moves the block under the pointer by four cells, it stops at its first and its last column, and a dim `‹` or `›` stands in the edge cell of a row that goes on.
- [ ] AC2 Given each block, then its rows, its edge marks and its offset after each step equal the recording, or AC1's last sentence where nothing was recorded, and only the block under the pointer moves. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given `RYUZI_HORIZONTAL_SCROLL=0`, then tables and code wrap as today. Verify: the tests of `tests/fixtures/terminal/table-cell-wraps-120x40.json` run with the variable.
- [ ] AC4 Given a scrolled block, then a copy holds the recorded text, a click on a link opens the whole address, and a click on a result still opens it. Verify: the same test.
- [ ] AC5 Given a reply that still streams, then a block keeps its offset while it grows. Verify: a test at the adapter seam.
- [ ] AC6 The classic renderer, the screen-reader mode, an export and a plan's dialog stay as they are, unless the recording shows a plan that scrolls. On a Provider other than Anthropic blocks scroll too. Verify: their existing tests pass, and one test on an OpenAI Model.
- [ ] AC7 The ledger row of R90 has the state `delivered` with the fixture and tests, or `partial` with a gap that says that the form follows the changelog and not a recording. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: reply/sideways-scroll.
Touches shared: `markdown.rs` and the mouse dispatch.
Out of scope: a table inside a list as such (142), and the diff panel.

## Open questions

None.
