---
id: f02-terminal-interaction/47
type: story
title: "Vim puts saved text back and repeats or undoes a change"
status: ready-for-agent
blocked_by: [07, 46]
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

# 47: Vim puts saved text back and repeats or undoes a change

## Outcome

Demo path: With `editorMode` set to `vim`, yank a line, press `p`, repeat with `.` and undo with `u`.

## Why

The effect of a yank becomes visible on paste. Spec: f02-terminal-interaction R50.

## Interfaces

Consumes (exists at this ticket's base):
- The range edit and change record (from 45).
- The text object, scope and count for repeat (from 46).
- The draft undo effect of `chat:undo` (from 07).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `vim-registers-and-repeat-120x40.json` through the stock harness. Start from known drafts and Esc. Try `p P` with empty, characterwise and linewise registers, after visual replacement, and with counts. Include `0dwp`. Repeat insertion, deletion, object change, replace, indent, join and paste with `.` and counted `.`. Undo each and try a repeat without a prior change. Keep the draft, mode, selection and cursor after each key. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Restore the recorded text on the recorded side and preserve linewise boundaries (`ht`, `Ee` and `Wt`). Respect count overrides, last-change and undo boundaries (`Ht`, `onDotRepeat`, `onUndo`). Verify: compare register contents by subsequent paste and assert the draft after repeat and undo.
- [ ] AC3 Each sequence reproduces the recorded draft, mode, highlighted cells and cursor, including an incomplete command cancelled by Esc. Verify: replay AC1 at AS2 and compare each step in the Vim state tests.
- [ ] AC4 Update the proof and state of R50 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`. Use chunk-d3cxpte3.js for transitions outside the recording.

## Scope

Owns: composer/vim-mode.
Touches shared: the Vim command state in the composer.
Out of scope: the ordinary undo key binding (07).

## Open questions

None.
