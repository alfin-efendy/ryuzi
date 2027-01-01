---
id: f02-terminal-interaction/140
type: story
title: "Bold and italic text in a reply is drawn bold and italic"
status: ready-for-agent
blocked_by: []
covers: [R13]
areas: [reply/emphasis]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 140: Bold and italic text in a reply is drawn bold and italic

## Outcome

`**word**` and `*word*` in a reply are bold and italic on the screen. Demo path: let the mock Provider answer `This is **bold** and *italic*.` and look at the cells.

## Why

Ryuzi removes the signs and draws the words plain, in every reply. `tests/fixtures/terminal/table-cell-wraps-120x40.json` (`colour`, `marks`) records the reference's cells as bold and italic. The ledger row of R13 says so, and no ticket carried it. Spec: f02-terminal-interaction R13.

## Interfaces

Consumes (exists at this ticket's base):
- The parser of inline marks and the laid rows with their styles (`apps/cli/src/adapters/input/tui/markdown.rs`).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, in fullscreen and classic at 120x40, when a reply holds bold, italic, bold with italic inside, both signs of each, bold over a wrapped line, bold in a heading, a list item, a quote, a table cell and a link's label, inline code inside bold, and signs that are not closed, then the cells and their attributes are recorded, with and without `NO_COLOR`. Verify: the new fixture tests/fixtures/terminal/reply-emphasis-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each reply, then the text, the cells and the attributes equal the recording in both renderers. Verify: a test at the terminal seam compares the fixture, and the case `marks` of `tests/fixtures/terminal/table-cell-wraps-120x40.json` is compared with its attributes.
- [ ] AC3 A copy, an export and the next request hold the text as before. Verify: their existing tests pass.
- [ ] AC4 The screen-reader mode reads the words without an attribute. Verify: its existing tests pass.
- [ ] AC5 The ledger row of R13 cites the fixture and tests and loses this part of its gap. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Scope

Owns: reply/emphasis.
Touches shared: `markdown.rs`, which 142 changes in another function.
Out of scope: text that the user typed, and a plan's dialog where the recording shows no emphasis.

## Open questions

None.
