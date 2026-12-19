---
id: f02-terminal-interaction/11
type: story
title: "The draft enters Vim modes and shows the current mode"
status: ready-for-agent
blocked_by: [03]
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

# 11: The draft enters Vim modes and shows the current mode

## Outcome

Demo path: Start with `editorMode` set to `vim`, type text and press Esc, `v`, `V` and Esc. Watch the cursor, selection and mode indicator.

## Why

The status command needs the current mode even when the footer hides it. Spec: f02-terminal-interaction R50.

## Interfaces

Consumes (exists at this ticket's base):
- The action lookup and draft key routing (from 03).
- The draft text, cursor and footer (existing).

Produces:
- The current `vim.mode`, one of `INSERT`, `NORMAL`, `VISUAL` or `VISUAL LINE` when Vim is enabled, independent of the drawn indicator. The draft retains a cursor and a visual anchor.

## Acceptance criteria

- [ ] AC1 Record `vim-modes-120x40.json` through the stock harness. Use single keys and multiline drafts. Capture start, INSERT to NORMAL, repeated Esc on empty and nonempty drafts, `i I a A o O`, `v V`, visual kind changes and exits. Record `jj` within and beyond 1000 ms (chunk-d3cxpte3.js `Gt`) with `vimInsertModeRemaps` set to `{"jj":"<Esc>"}`. Try invalid keys and targets. Repeat literal keys with normal, absent and invalid `editorMode`. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Match the recorded draft, visual anchor, cursor and indicator after each transition. Expose the current mode even when no indicator appears. Compare the NORMAL suppression and `-- INSERT --`, `-- VISUAL --` and `-- VISUAL LINE --` against chunk-7efwbsvy.js `vimIndicatorShown`. Verify: AS2 and state transition tests, including Esc with a draft.
- [ ] AC3 Apply chunk-d3cxpte3.js `hn` to INSERT remaps. After NFC require two code points outside Unicode categories C and Z, two cells total and a case-insensitive `<Esc>` target. Match the recorded timing. Other editor modes keep ordinary keys. Verify: test the filter and replay the valid and rejected sequences at AS2.
- [ ] AC4 Update the proof and state of R50 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: composer/vim-mode.
Touches shared: the shell frame and its input adapter.
Out of scope: motions (44), operators (45), text objects (46), registers and repeat (47), and the settings panel.

## Open questions

None.
