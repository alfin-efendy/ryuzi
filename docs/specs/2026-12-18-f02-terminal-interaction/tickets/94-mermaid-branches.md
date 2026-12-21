---
id: f02-terminal-interaction/94
type: story
title: "Route Mermaid branches and retry crowded layouts"
status: ready-for-agent
blocked_by: [93]
covers: [R84, R86]
areas: [screen/mermaid-flow]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 94: Route Mermaid branches and retry crowded layouts

## Outcome

Demo path: Read the split and join in `branch`, then the drawing that needs tighter spacing in `compact`.

## Why

A graph can fit only after ordering its ranks and sharing tracks across links. Spec: f02-terminal-interaction R84, R86, D28.

## Interfaces

Consumes:
- `replay(launch, case) → prompt, original reply, visible rows, cell styles and clipping` (from 89)
- `flow(statements, available cells) → simple path rows or decline` (from 93)

Produces:
- `flow(statements, available cells) → forward graph rows or decline`. Keep the ranks, gap tracks and coordinate mapping available for return paths in 95.

## Acceptance criteria

- [ ] AC1 Draw `branch` in `seed-full-*` and `seed-classic-*` and `compact` in `more-full-*` and `more-classic-*`. Verify: compare section 1, including rounded ends, the yes label, dotted and thick strokes, join and compact spacing.
- [ ] AC2 Follow `Oe/ht/Re` in section 4, steps 1–2. Identify loops for 95 and rank the remaining edges by longest path. Insert crossings in edge order with the head and label only on the last segment. Verify: test unequal path lengths, crossing depth, stable order and 1,000 versus 1,001 total spans (`ft`). Reject duplicate links and any labelled incoming edge at a join.
- [ ] AC3 Apply four stable neighbour-order sweeps (`De/Re`) then four centre sweeps (`gt/pe`) in the directions of steps 3–4. Verify: unit-test ties, isolated nodes, incoming label slots, two-sided packing, rounding and normalisation on both axes.
- [ ] AC4 Group nonstraight segments and take the first eligible track group by `xt` in step 6. Verify: test shared destinations, multiple exits, conflicting tracks and no eligible group. At the gap boundary test 64 segments including straight ones and 24 groups, then 65 and 25 separately (`pt/mt`). Structural failure keeps source.
- [ ] AC5 Place gaps, labels and paths by `Re/O/Ft` in steps 7–9. Retry compact only on width or area excess (`_e`). Verify: test both spacing pairs on both axes, early and final width rejection, the 400,000-cell guard before allocation, compact success and failure, and no retry for structural failure.
- [ ] AC6 The new comparisons and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` on Windows, including the ignored conhost tests.
- [ ] AC7 Add AS2 proof and remaining work to R84 and R86. Keep returns and group fit open for 95. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use [Mermaid fences](../research/mermaid-fences.md), section 1, and `tests/fixtures/terminal/mermaid-fences-120x40.json`. Replay Ryuzi only. Keep the recording unchanged. Use 89’s fixture reader in `terminal_theme` at AS2 on inbox conhost with `tools/conpty-capture` and a mock Provider (ADRs 0001 and 0083). Compare fullscreen and classic in dark theme with true colour at 120×40 and 80×24, resizing before the first prompt. Submit with Enter and wait for the last paragraph. Align the visible reply rows and compare cells including spaces, foreground, background, attributes, wrapping and adjacent paragraphs. Check the composer stays unchanged and the next request carries the original reply wherever a Turn follows.

Treat rules outside the recordings as traced unit cases. If the trace differs, follow the cells, pin them in a regression test and report the difference to the orchestrator. Stop only for an irreconcilable conflict or a change requiring an ADR.

## Scope

Owns: screen/mermaid-flow. Implement forward graph placement and drawing in Rust.
Touches shared: The ordered graph and straight paths from 93.
Out of scope: Return channels and summary rows (95). Add no Mermaid control or dependency. Copy and ship no reference code or assets.

## Hints (may be stale)

Most work goes in a private flow layout module `layout.rs` beside the flow parser. Section 4 names the functions in `chunk-916hpqcv.js`. Use the Rust helpers from section 3’s implementation in 90.

## Open questions

None.
