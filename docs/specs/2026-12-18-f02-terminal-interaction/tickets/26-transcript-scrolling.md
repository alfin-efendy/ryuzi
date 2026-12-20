---
id: f02-terminal-interaction/26
type: story
title: "Keys scroll the fullscreen transcript and preserve partial rows"
status: ready-for-agent
blocked_by: [04]
covers: [R20]
areas: [screen/scrolling]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 26: Keys scroll the fullscreen transcript and preserve partial rows

## Outcome

Demo path: Page up in a long reply, step through a wrapped entry and press Ctrl+End. Compare the hint and the visible part of each row.

## Why

The key path misses the visible top row and the jump hint when entries cross the viewport. Spec: f02-terminal-interaction R20.

## Interfaces

Consumes (exists at this ticket's base):
- Transcript and Scroll bindings for line, half page, full page, page and either end (from 04).

Produces:
- The visible transcript range and its screen-to-text coordinates after a scroll action.

## Acceptance criteria

- [ ] AC1 Replay `scroll-hint-cells-120x40.json` and `scroll-hint-cells-80x24.json` at their native sizes. Match each `variants` step, including cells overwritten by the pill and surviving wide cells. Verify: AS2 compares the top row, last transcript row and `expected.hintCells` after PageUp, PageDown and Ctrl+End.
- [ ] AC2 Record `transcript-keys-120x40.json` through the stock harness. Fill gaps in the two existing recordings only. Use the Transcript and Scroll bindings of chunk-z0vtgbmd.js `g8` listed in 04. Include the last row of a one-row entry above a permission prompt, and streaming at the bottom and scrolled up with `autoScrollEnabled` true, false and absent. Capture visible boundaries and the hint after each key and tick. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC3 Match line, half-page, page and end positions in both contexts, clipping at either end. Preserve row zero or blank it exactly as the prompt case shows. Follow new output and return to the bottom only in the recorded states. Verify: AS2 replays AC2 and viewport tests compare the visible ranges.
- [ ] AC4 Update the proof and state of R20 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/scrolling.
Touches shared: the shell frame and its input adapter.
Out of scope: wheel speed and acceleration (50), selection (27).

## Open questions

None.
