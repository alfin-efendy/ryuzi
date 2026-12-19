---
id: f02-terminal-interaction/56
type: story
title: "Submitted command backgrounds end at the recorded cell"
status: ready-for-agent
blocked_by: []
covers: [R76]
areas: [screen/command-echo]
size: S
risk: low
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 56: Submitted command backgrounds end at the recorded cell

## Outcome

Demo path: Submit `/color red` and compare the last shaded cell with the echo of `/effort`.

## Why

The renderer fills every submitted row, so the colour comparison in 33 misses a visible difference. Spec: f02-terminal-interaction R76.

## Interfaces

Consumes (exists at this ticket's base):
- The existing `Entry::Submitted` rows and theme spans in `view.rs` and `theme.rs`.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `command-echo-120x40.json` through the stock harness. Capture styled spans for `/rename Alpha`, `/tui`, `/color red` and `/effort low`. Include a normal prompt, wide text, wrapping and a resize. Record the text width and exclusive background end per row. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Match `prompt-bar-colour-120x40.json` `colors` step red, row 6, where the text uses 12 cells and the background ends at 13 exclusive. Match each AC1 end, including the full-width effort case where recorded. Verify: compare styled cells at AS2 and test the right edge and wide graphemes without changing prompt bar colours.
- [ ] AC3 Update the proof and state of R76 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/command-echo.
Touches shared: the shell frame and its input adapter.
Out of scope: the prompt bar itself (33) and notice timing (57).

## Open questions

None.
