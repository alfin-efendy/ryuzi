---
id: f02-terminal-interaction/53
type: story
title: "Terminal glyphs fall back when Unicode support is unmarked"
status: ready-for-agent
blocked_by: []
covers: [R75]
areas: [terminal/glyphs]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 53: Terminal glyphs fall back when Unicode support is unmarked

## Outcome

Demo path: Open the slash menu with and without a Unicode marker. Compare the prompt and menu pointer after each launch.

## Why

The fixed pointer differs from the recorded prompt and menu. Spec: f02-terminal-interaction R75.

## Interfaces

Consumes (exists at this ticket's base):
- The existing environment reader and terminal identity from ticket 37.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Derive the Windows predicate and a complete table of differing glyph pairs from the `We` export of chunk-hek8j1zg.js, imported by chunk-7efwbsvy.js. Include every branch, even if no recorded screen uses it. Put the variable tests, both strings per glyph and source-only cases in fixture `coverage`. Verify: compare the table with both source branches and `terminal-setup-120x40.json` `identity.notThisTicket`.
- [ ] AC2 Exercise each predicate alone, all absent and conflicting markers. Include `WT_SESSION`, `TERM_PROGRAM=vscode`, `TERM` values `xterm-256color`, `alacritty` and the `rxvt-unicode` prefix, and `TERMINAL_EMULATOR=JetBrains-JediTerm` (the same fixture). Match every `cases` entry’s `menu.pointer` and first result row. Verify: environment matrix and AS2 replay, including `>` for `❯` without a marker.
- [ ] AC3 Use the selected table throughout the screen. Check `pointer`, `tick`, `cross`, `warning`, `circle`, `circleDouble`, `circleFilled`, `star`, `lozenge`, `arrowUp`, `arrowDown`, `arrowRight`, `triangleDownSmall`, `triangleRightSmall`, `checkboxOn`, `checkboxOff`, `radioOn` and `radioOff` against the `We` uses in chunk-7efwbsvy.js. Leave invariant symbols unchanged. Verify: unit tests of every AC1 pair and AS2 against `key-decoding-120x40.json` `expected.launches`, including `altgr-no-wt` draft rows and cursor.
- [ ] AC4 Update the proof and state of R75 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: terminal/glyphs.
Touches shared: the shell frame and its input adapter.
Out of scope: the Apple_Terminal header logo and changing key decoding.

## Open questions

None.
