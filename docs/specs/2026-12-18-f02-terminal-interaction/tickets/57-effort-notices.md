---
id: f02-terminal-interaction/57
type: story
title: "The effort indicator returns after a key notice expires"
status: ready-for-agent
blocked_by: [03]
covers: [R77]
areas: [screen/effort-notices]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 57: The effort indicator returns after a key notice expires

## Outcome

Demo path: Watch the effort indicator, trigger a chord timeout and let the notice expire without typing.

## Why

A shared timer cannot explain the recorded change without another submission. Spec: f02-terminal-interaction R77.

## Interfaces

Consumes (exists at this ticket's base):
- The chord timeout notice (from 03).
- Existing effort display, hint timer and composer frame.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `effort-notices-120x40.json` through the stock harness. Sample row 35 from startup through `/effort`, a colour command and idle time with no further submission. Interrupt the indicator with a chord timeout and a second key notice. Keep timestamps and the last frame before and first after each change. Repeat to bound durations. Verify: inspect the fixture for the keys or inputs, resulting rows and evidence id.
- [ ] AC2 Match the text, styles, position and disappearance of the effort notice. Compare `prompt-bar-colour-120x40.json` `start` and `colors` red and blue, including the absent row. Verify: use a controlled clock at the recorded boundaries and compare the AS2 frames.
- [ ] AC3 When a key notice expires, restore the still-applicable effort indicator without another input. Expiry of an older notice must not clear its replacement. Verify: compare each AC1 transition including overlapping notices, without sleeping past the restored row.
- [ ] AC4 Update the proof and state of R77 in `ledger.md`. Keep each remaining gap and its ticket until all parts are covered. Regenerate `index.md`. Verify: inspect the tests named in the ledger and run `make docs-check`.

## Test seam

Use the stock harness on conhost for AS2 (ADR 0001). Record new cases at 120x40. Keep fixtures under `tests/fixtures/terminal/`. Record build 2.1.337, inputs and steps. The recording decides any discrepancy. Name source-only cases and their symbols in `coverage`.

## Scope

Owns: screen/effort-notices.
Touches shared: the shell frame and its input adapter.
Out of scope: choosing the effort level (F04) and command echo style (56).

## Open questions

None.
