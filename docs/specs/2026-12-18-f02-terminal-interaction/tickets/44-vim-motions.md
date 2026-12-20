---
id: f02-terminal-interaction/44
type: story
title: "Vim motions and finds move through the draft"
status: ready-for-agent
blocked_by: [11]
covers: [R50]
areas: [composer/vim-mode]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 44: Vim motions and finds move through the draft

## Outcome

Demo path: With `editorMode` set to `vim`, move through a wrapped draft with `j` and `gj` and repeat a character search.

## Why

Moving by screen row and by logical line can land on different characters. Spec: f02-terminal-interaction R50.

## Interfaces

Consumes (exists at this ticket's base):
- The current `vim.mode`, draft cursor and visual anchor (from 11).

Produces:
- A motion yields a destination and desired column for a count, preserving the last find. Visual mode gives the anchored range.

## Acceptance criteria

- [ ] AC1 Record `vim-motions-120x40.json` through the stock harness. Start from known drafts and Esc. In NORMAL and both visual modes try `h l`, Space, Backspace, `j k gj gk w b e W B E 0 ^ $ G gg %` with and without counts. Try `f F t T` with hits, misses and `; ,`. Include brackets, a tab, a combining mark and unequal lines. Keep the draft, mode, selection and cursor after each key. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Resolve counts, wrap boundaries, desired column and repeated finds as `mt`, `Ht`, `wn`, `Rn`, `zt` and `qt` do. Visual moves extend from the anchor. Verify: compare offsets, last find and selected range for AC1 and counts at the `gt` cap.
- [ ] AC3 Each sequence reproduces the recorded draft, mode, highlighted cells and cursor, including an incomplete command cancelled by Esc. Verify: replay AC1 at AS2 and compare each step in the Vim state tests.
- [ ] AC4 Update the proof and state of R50 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`. Use chunk-d3cxpte3.js for transitions outside the recording.

## Scope

Owns: composer/vim-mode.
Touches shared: the Vim command state in the composer.
Out of scope: editing the range (45).

## Open questions

None.
