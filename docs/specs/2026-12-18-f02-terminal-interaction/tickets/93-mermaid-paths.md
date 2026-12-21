---
id: f02-terminal-interaction/93
type: story
title: "Draw simple Mermaid flowcharts in the available columns"
status: ready-for-agent
blocked_by: [90]
covers: [R84, R83, R86]
areas: [screen/mermaid-flow]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 93: Draw simple Mermaid flowcharts in the available columns

## Outcome

Demo path: Submit `flow` and follow the arrow from A to B. Submit `fit` at each width and see the narrower reply keep the source.

## Why

Simple paths establish the box sizes and the exact width available before routing branches. Spec: f02-terminal-interaction R84, R83, R86, D28.

## Interfaces

Consumes:
- `replay(launch, case) → prompt, original reply, visible rows, cell styles and clipping` (from 89)
- `diagram(statements, available cells) → kind and rows or decline` (from 90)

Produces:
- `flow(statements, available cells) → simple path rows or decline`. Retain ordered nodes, shapes, labels, directed pairs, strokes and heads for 94.

## Acceptance criteria

- [ ] AC1 Compare `flow`, `list` and `fit` in `seed-full-*` and `seed-classic-*` and `twice`, `edge` and `over` in `more-full-*` and `more-classic-*`. Verify: match section 1 at AS2. The `list` drawing starts at column 2. The label of 80 Zs draws at 120 only. At both sizes `edge` draws at columns minus two and `over` stays source.
- [ ] AC2 Accept `graph` and `flowchart` with default TD, TB as TD, BT, LR and RL (`Ie/bt`). Read IDs, chains and sets in insertion order (`Mt/Le/kt/J`). Verify: unit-test both headers, every direction, missing nodes, invalid or trailing syntax, left-major fan-out expansion, duplicate IDs in a set and duplicate pairs. Test 200 nodes and 400 pairs and one past each before placement.
- [ ] AC3 Apply `kt/yt` longest opener first and `_/Y` to final labels. Verify: test all eight shapes, quoted closers, missing delimiters, forbidden leading slashes, `:::`, bare reuse, repeated and conflicting labels, rounding changes and hidden-cost overflow.
- [ ] AC4 Follow `St/ie` for solid, thick and dotted runs with and without heads. Verify: test every form in section 4, inline and pipe labels, longer runs, excluded ends, missing pipes, dangling arrows and incomplete chains. Replay `malformed` and `wide` to confirm whole-fence fallback.
- [ ] AC5 Place simple paths by `Re/ht` and section 4’s normal rank and gap rules. Map upright labels with `O` and paint straight links, labels and heads with `Ft/U/Ce`. Verify: test reflected directions, centred multiline boxes, removal of the link back to each arrowhead and the `_e` width and area bounds. Keep unsupported placements intact until 94–95.
- [ ] AC6 The new comparisons and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` on Windows, including the ignored conhost tests.
- [ ] AC7 Update R84, R83 and R86 with tests, remaining gaps and next open tickets. Keep routing work open for 94–95. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use [Mermaid fences](../research/mermaid-fences.md), section 1, and `tests/fixtures/terminal/mermaid-fences-120x40.json`. Replay Ryuzi only. Keep the recording unchanged. Use 89’s fixture reader in `terminal_theme` at AS2 on inbox conhost with `tools/conpty-capture` and a mock Provider (ADRs 0001 and 0083). Compare fullscreen and classic in dark theme with true colour at 120×40 and 80×24, resizing before the first prompt. Submit with Enter and wait for the last paragraph. Align the visible reply rows and compare cells including spaces, foreground, background, attributes, wrapping and adjacent paragraphs. Check the composer stays unchanged and the next request carries the original reply wherever a Turn follows.

Treat rules outside the recordings as traced unit cases. If the trace differs, follow the cells, pin them in a regression test and report the difference to the orchestrator. Stop only for an irreconcilable conflict or a change requiring an ADR.

## Scope

Owns: screen/mermaid-flow. Build the flow parser and straight paths.
Touches shared: The flow entry point from 90 and its own `terminal_theme` cases. Leave the sequence branch independent.
Out of scope: Crossings, joins, compact retry, returns and subgraphs. Add no Mermaid control or dependency. Copy and ship no reference code or assets.

## Hints (may be stale)

Most work goes in a new private `flow.rs` in the terminal adapter. Keep `stock` in 89’s source comparison at the ordinary Markdown boundary. The new Session now follows `seed-full-120/flow`. Section 4 names the functions in `chunk-916hpqcv.js`. Use the Rust helpers from section 3’s implementation in 90.

## Open questions

None.
