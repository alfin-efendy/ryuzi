---
id: f02-terminal-interaction/45
type: story
title: "Vim operators edit motions and visual selections"
status: ready-for-agent
blocked_by: [44]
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

# 45: Vim operators edit motions and visual selections

## Outcome

Demo path: With `editorMode` set to `vim`, type `hello world`, press Esc, `0dw` and compare the remaining word.

## Why

Editing a motion or a line must preserve the affected text for paste. Spec: f02-terminal-interaction R50.

## Interfaces

Consumes (exists at this ticket's base):
- The motion destination, desired column, last find and anchored range (from 44).

Produces:
- An edit takes an operator and range, yields the affected text and linewise flag and records the change kind and count.

## Acceptance criteria

- [ ] AC1 Record `vim-operators-120x40.json` through the stock harness. Start from known drafts and Esc. Exercise `d c y` doubled and with counts before and after the operator, a word, a find, a line motion, `gg` and `gj`. Try `>> << r ~ x X s S J D C Y`. Apply the operators and `u U o R` to visual selections. Capture insert text after changes and a failed find. Keep the draft, mode, selection and cursor after each key. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Match ranges, linewise edits, indentation, replacements, joins and returns to INSERT from `Qe`, `Ht`, `$t`, `Sn` and `qt`. A yank keeps the draft. Verify: table tests compare the changed text, affected range and linewise flag for each operator.
- [ ] AC3 Each sequence reproduces the recorded draft, mode, highlighted cells and cursor, including an incomplete command cancelled by Esc. Verify: replay AC1 at AS2 and compare each step in the Vim state tests.
- [ ] AC4 Update the proof and state of R50 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`. Use chunk-d3cxpte3.js for transitions outside the recording.

## Scope

Owns: composer/vim-mode.
Touches shared: the Vim command state in the composer.
Out of scope: text objects (46), register playback, NORMAL undo and repeat (47).

## Open questions

None.
