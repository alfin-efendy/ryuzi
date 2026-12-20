---
id: f02-terminal-interaction/46
type: story
title: "Vim operators select inner and surrounding text objects"
status: ready-for-agent
blocked_by: [45]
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

# 46: Vim operators select inner and surrounding text objects

## Outcome

Demo path: With `editorMode` set to `vim`, use `diw` and `ca(` in separate copies of a draft and compare their ranges.

## Why

Delimiters change the selected range of an edit. Spec: f02-terminal-interaction R50.

## Interfaces

Consumes (exists at this ticket's base):
- The operator and range edit, affected text and linewise flag (from 45).

Produces:
- The range edit also accepts a text object, inner or around scope and count, keeping them for repeat.

## Acceptance criteria

- [ ] AC1 Record `vim-text-objects-120x40.json` through the stock harness. Start from known drafts and Esc. Exercise `i` and `a` after `d c y` and in visual mode. Cover `w W`, both sides of `() [] {} <>`, `b B`, single and double quotes and backticks. Include nested, missing and empty pairs and counts. Keep the draft, mode, selection and cursor after each key. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Use the object set `Je` and scope map `ze`. Match `In` and `An` for selection boundaries, inclusion of whitespace and failed matches. Verify: compare each selected range and resulting edit in a table test.
- [ ] AC3 Each sequence reproduces the recorded draft, mode, highlighted cells and cursor, including an incomplete command cancelled by Esc. Verify: replay AC1 at AS2 and compare each step in the Vim state tests.
- [ ] AC4 Update the proof and state of R50 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`. Use chunk-d3cxpte3.js for transitions outside the recording.

## Scope

Owns: composer/vim-mode.
Touches shared: the Vim command state in the composer.
Out of scope: register playback (47).

## Open questions

None.
