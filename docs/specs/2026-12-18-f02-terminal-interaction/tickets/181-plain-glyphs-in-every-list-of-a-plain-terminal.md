---
id: f02-terminal-interaction/181
type: story
title: "Every list and panel draws plain glyphs in a terminal that is not known to show Unicode"
status: ready-for-agent
blocked_by: []
covers: [R75]
areas: [terminal/glyphs-in-every-list]
size: M
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 181: Every list and panel draws plain glyphs in a terminal that is not known to show Unicode

## Outcome

In a console that no variable marks as a Unicode terminal, the pointers, ticks and boxes of every dialog are the plain ones, as the prompt and the command menu already are. Demo path: start the shell in the inbox console host without `WT_SESSION`, open `/model`, and see `>` before the chosen row.

## Why

Ryuzi takes the prompt, the command menu, the question dialog's options and the agent rows from its glyph table (`apps/cli/src/adapters/input/tui/glyphs.rs`), and more than thirty other files of the shell write `❯`, `✔`, `✘` or `⚠` themselves. The ledger said that nothing shows what the other lists take. The source does: 45 modules of 2.1.337 import the table (chunk-hek8j1zg.js), and the row of the shared list (chunk-mj5w9p1s.js) and of the multi-select list (chunk-w66j2zem.js) draw their pointer and tick from it. So one screen of Ryuzi mixes both sets today. Spec: f02-terminal-interaction R75.

## Interfaces

Consumes (exists at this ticket's base):
- The glyph table, chosen once from the variables of the terminal (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Given the reference build run under the measuring rules of `D:/ryuzi-probes/orchestrator/stock/TASK-HEADER.md`, with no variable that marks a Unicode terminal, when these are open: the trust dialog, a settings error, permission prompts for Bash and Edit, a plan's prompt, a question with one choice and with several, its review, `/model`, `/theme`, `/permissions`, `/hooks`, `/mcp`, `/plugin`, `/skills`, `/memory`, `/resume`, `/rewind`, `/help`, `/export`, `/effort` and the background list, then every cell that holds a glyph is recorded, with the same screens under `WT_SESSION=1` beside them. Verify: the new fixture tests/fixtures/terminal/plain-glyphs-in-lists-120x40.json exists, names the reference build, and `make docs-check` accepts it.
- [ ] AC2 Given each screen without a marker, then Ryuzi draws the recorded string at the recorded cell, and the columns beside a wider string such as `[×]` stand where recorded. Verify: a test at the terminal seam compares the fixture.
- [ ] AC3 Given the same screens with a marker, then no cell changes from today. Verify: the existing terminal tests pass without a changed fixture.
- [ ] AC4 No file of the shell outside `glyphs.rs` writes a glyph of the table itself, except where the recording shows that the reference keeps it. Verify: a test reads the shell's sources, without their tests, and fails on a literal that its short list of exceptions does not name.
- [ ] AC5 A click on a row, the screen-reader mode and a copy work on the plain glyphs as on the others. Verify: the click tests of two lists and one test of the screen-reader mode run without a marker.
- [ ] AC6 The ledger row of R75 has the state `delivered` with the fixture and tests. Verify: `make docs-index` and `make docs-check` pass, and the row is read.

## Test seam

AS2 of the root spec on conhost at 120x40 (ADR 0001), against the mock Provider on loopback. Where a recording disagrees with the static reading named in Why, the recording decides, a test pins it, and the pull request names the difference.

## Edge cases to pin

- A glyph that stands in a Model's reply or a tool's result is text and stays.
- The panels that only Ryuzi has (`/connect`, Combos) take the table too.

## Scope

Owns: terminal/glyphs-in-every-list.
Touches shared: one line in most dialogs. 153 also touches every dialog, and the two merge by function.
Out of scope: the words of the hints (153), colours (141), and Windows Terminal itself (f15/R23).

## Open questions

None.
