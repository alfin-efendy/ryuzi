---
id: f02-terminal-interaction/63
type: task
title: "Apply the reference grammar rules and measure work per call"
status: ready-for-agent
blocked_by: [62]
covers: [R4]
areas: [highlight/registry]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 63: Apply the reference grammar rules and measure work per call

## Outcome

The terminal adapter returns a scope tree with its work charge or the original plain text. A test can cross a grammar ceiling without exhausting the script engine.

## Why

Replies and Edit lines need the reference’s substitutions and per-call limits before their own budgets can be applied. Spec: f02-terminal-interaction R4.

## Interfaces

Consumes (exists at this ticket's base):
- `highlight(canonical, text) → scope tree or plain(text, reason)` (from 62)

Produces (exact, because other tickets build on it):
- `bounded(canonical, text) → {tree or plain(text, reason), spent}`. Keep the original text and distinguish a thrown error from a skipped call. Charge the work measured by Registry `ee`.
- `line_cost(canonical, text) → dPa cost for the limiting grammar`. Include the appended newline for Edit.

## Acceptance criteria

- [ ] AC1 Rebuild Registry `je`, `ce` and `oe` behaviour in Ryuzi code for the grammars and fields listed under “Rust engine with grammars as data”. Keep vendored bytes and the upstream baseline intact. Verify: test each affected grammar with inputs that distinguish the substitutions, including `ini` for TOML, and cite the source symbols.
- [ ] AC2 Check lengths in UTF-16 units. For lengths up to 8,000 within the work limit, use `Y`. Otherwise apply `J`, `cPa` and `uPa` to reachable grammars. The “Limits” table gives 8,000 for `http` and `nestedtext`, 16,000 for `asciidoc`, 20,000 for `gcode`, `sas` and `wren`, and 50,000 by default. Verify: test each ceiling and the next unit, a supplementary character and a tighter reachable grammar.
- [ ] AC3 Match `dPa`, `T`, `q` and `X` for runs longer than 256 and the Markdown exception with and without `script` or `style` openers. Above 16,000,000 use the reference fallback. Verify: unit-test the cost and boundary on both paths using the formulas in “Limits”.
- [ ] AC4 Charge tree work as `I`, `V` and `ee` do for nodes, text, line breaks at depth and grafts. Allow `4096 + length × (24 + 3 × g)` with `g` capped by the loaded language count and 64. Height above 32 exhausts the budget. Verify: compare charges at and across both bounds and check plain fallback for `HighlightBoundError` and `HighlightLimitError`.
- [ ] AC5 Identify the substitutions and grammar, cost and tree boundaries as source-derived in the case (f) fixture’s `coverage`. The recorded screens cannot show the internal counters. Verify: review the source locations and keep recorded steps unchanged.
- [ ] AC6 Update R4 with the tests, remaining gaps and next open ticket. Keep `cedar` explicit. Verify: regenerate the index and run `make docs-check`.

## Test seam

Unit tests of Registry equivalents and adapter tests through the bounded tokenizer. Keep the unmodified upstream span checks from 62 separate from the reference behaviour tests.

## Scope

Owns: highlight/registry.
Touches shared: The registry from 62 and `coverage` in `tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json`.
Out of scope: Per-message and cumulative hunk budgets, display and notices.

## Hints (may be stale)

Read [highlighting-engine.md](../research/highlighting-engine.md) and [highlighting-measurements.md](../research/highlighting-measurements.md) with [ADR 0085](../../../adr/0085-run-highlight-js-in-quickjs.md). Read `chunk-zy0nrb0r.js` for Registry and the inventory’s “Limits” section. Measurements section 7 tests individual upstream expressions only.

## Open questions

None.
