---
id: f02-terminal-interaction/65
type: story
title: "Draw Edit result lines and changed words even with highlighting off"
status: ready-for-agent
blocked_by: [18]
covers: [R4]
areas: [highlight/edit]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 65: Draw Edit result lines and changed words even with highlighting off

## Outcome

The user can see which words an Edit changed with syntax colours on or off. Demo path: Replay the `lib.rs` Update under `off` and `dark` and compare the added and removed lines.

## Why

R4 still lacks the recorded theme colours for disabled Edit results. The enabled path also needs line and word backgrounds independent of syntax. Spec: f02-terminal-interaction R4.

## Interfaces

Consumes (exists at this ticket's base):
- The existing Edit result rows, resolved theme tokens, colour level and highlighting controls. Case (f) was recorded in 18.

Produces (exact, because other tickets build on it):
- `edit_base(hunk, theme, level, dimmed, highlighting) → rows with gutters, markers, base styles and word ranges`. Preserve line kind, source text and code cell boundaries for syntax foregrounds.

## Acceptance criteria

- [ ] AC1 With highlighting disabled, reproduce the entire `off` Edit result regions without syntax calls. In `edit-rs` rows 27 and 28 the line and word backgrounds are `#7a2936` and `#b3596b` for deletion, `#225c2b` and `#38a660` for addition. Verify: compare the rows and styles of `edit-rs`, `edit-ts` and `edit-py` at AS2.
- [ ] AC2 With highlighting enabled, draw gutters, markers, padding and line backgrounds from Edit `ae`, `F`, `ue` and the “Line and word backgrounds” table. Keep removals free of syntax styles. Verify: compare these cells and all removal styles at AS2 in `dark`, `light`, `dark-ansi` and `custom`. Include `dark-ansi` Rust row 27’s `fg=9` then `dim,fg=7`.
- [ ] AC3 Apply `ve`, `re`, `Ne`, `qe`, `We` and `Ke` to pair changes in order and align word backgrounds to graphemes. Follow the 0.4 threshold and the early check at 32 tokens. Skip word bands on dimmed diffs. Verify: compare all recorded word ranges and test the threshold, early rejection, grapheme boundaries and dimmed rows in the adapter.
- [ ] AC4 Apply the source table’s colour-level and daltonized branches and `De` overrides for `diffAdded`, `diffRemoved`, `diffAddedWord`, `diffRemovedWord` and the dimmed line tokens. Verify: table-test the branches and valid and invalid overrides. Case (f)’s custom theme only overrides `autoAccept`. Distinguish the source tests from that recording.
- [ ] AC5 Update R4 with the tests, remaining gaps and next open ticket. Keep `cedar` explicit. Verify: regenerate the index and run `make docs-check`.

## Test seam

Compare case (f) of `tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json` at AS2 on conhost at 120x40. Follow `codeHighlighting` inputs and variant settings. Expand each step’s `styles` over `rows`, including spaces, padding and attributes. The recording wins. Name any residual by variant, step, row, column and expected and actual style in R4. Never adjust the fixture or special-case a cell to hide a difference. Use `codeHighlighting.edits` under each Update header. Only enabled context and addition syntax foregrounds wait for 66. Identify source-only tests for 67.

## Scope

Owns: highlight/edit.
Touches shared: The terminal adapter’s Edit result rows. Consume existing palettes and terminal colour detection.
Out of scope: Syntax foregrounds, the sidebar (R74) and Edit permission prompt colours at levels 0 and 2 (R5). F08 owns tool execution, file prompts, Bash diffs and `/diff` under R12, R36, R6 and R44.

## Hints (may be stale)

Read [highlighting-engine.md](../research/highlighting-engine.md) and [highlighting-measurements.md](../research/highlighting-measurements.md) with [ADR 0084](../../../adr/0084-run-highlight-js-in-quickjs.md). Read Edit `Q.buildRows` in `chunk-h3v5g6aa.js` and the disabled path from `chunk-nvn26ctv.js` `zTe`. Section 4 of the measurements excludes backgrounds and removals.

## Open questions

None.
