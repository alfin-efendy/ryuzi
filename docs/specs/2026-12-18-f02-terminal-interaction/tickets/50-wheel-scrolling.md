---
id: f02-terminal-interaction/50
type: story
title: "The mouse wheel follows the selected speed and acceleration"
status: ready-for-agent
blocked_by: [26]
covers: [R20, R21]
areas: [screen/wheel]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 50: The mouse wheel follows the selected speed and acceleration

## Outcome

Demo path: Compare a single notch and a burst before and after `/scroll-speed`.

## Why

The existing native reader counts notches without applying the recorded speed curve. Spec: f02-terminal-interaction R20, R21.

## Interfaces

Consumes (exists at this ticket's base):
- The visible transcript range after a scroll action (from 26).
- The native wheel reader (existing).

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 First record one SGR wheel notch over a scrollable reply with the stock `raw` step in `wheel-scroll-120x40.json`. If the report does not reach the reference on the ADR 0001 pseudo console, stop before implementation. Return a `needs-decision` report with what was sent and what arrived, including the bytes and observed rows. The Windows Terminal console host via `CONPTY_DLL` in `tools/conpty-capture` is being added to the harness. Try that host next when available. Building it is outside this ticket. Verify: inspect the sent bytes, mouse modes and top row before and after the notch.
- [ ] AC2 Extend that fixture with both directions, quick bursts and pauses. Try `wheelScrollAccelerationEnabled` on and off, `CLAUDE_CODE_SCROLL_SPEED` absent, 1, 5, 0, `abc` and 30. Record the menu, running `/scroll-speed`, accepting and cancelling, and the next notch. Verify: inspect timings, row deltas and saved choice.
- [ ] AC3 Apply `RYUZI_SCROLL_SPEED` (ADR 0004) and the recorded command choice. In chunk-h49vmghb.js `g` uses `parseFloat`, ignores nonpositive or invalid values and caps at 20. Follow `UUs` for defaults and chunk-apeq4vjx.js `scroll-speed` for availability. Verify: unit tests of parsing and AS2 and AS4 comparisons of AC2.
- [ ] AC4 Match the recorded acceleration, direction changes and decay in Windows (chunk-7efwbsvy.js `eio`). Verify: replay the notch times with a controlled clock and compare viewport positions at AS2.
- [ ] AC5 Update the proof and state of R20, R21 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/wheel.
Touches shared: the shell frame and its input adapter.
Out of scope: keyboard scrolling and text selection.

## Open questions

None.
