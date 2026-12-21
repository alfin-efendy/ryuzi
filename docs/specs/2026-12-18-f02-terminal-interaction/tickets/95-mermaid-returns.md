---
id: f02-terminal-interaction/95
type: story
title: "Draw Mermaid return paths and subgraph summaries"
status: ready-for-agent
blocked_by: [94]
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

# 95: Draw Mermaid return paths and subgraph summaries

## Outcome

Demo path: Follow the return path on the right of `cycle` and read the member labels beneath `group`.

## Why

Return channels and summaries can push an otherwise drawable graph over its limits. Spec: f02-terminal-interaction R84, R83, R86, D28.

## Interfaces

Consumes:
- `replay(launch, case) → prompt, original reply, visible rows, cell styles and clipping` (from 89)
- `flow(statements, available cells) → forward graph rows or decline` (from 94)

Produces:
- `flow(statements, available cells) → graph rows with returns and summaries or decline`. Include summary rows in the returned height.

## Acceptance criteria

- [ ] AC1 Draw `cycle` and `group` in `more-full-*` and `more-classic-*`. Verify: compare section 1’s BT return on the right and `subgraph One: Top, Done` below the boxes. Compare only the visible suffix for `more-classic-80/cycle`.
- [ ] AC2 Use `Oe/ht/Re` to mark self and active-stack edges, charge two spans each and order channels by rank difference (section 4, steps 1 and 5). Verify: test self loops, reverse pairs, stable ties, labelled joins including loops, span overflow and channels that exceed the width.
- [ ] AC3 Apply `xt` exceptions for loop entry and exit. Route across outside gaps using `Re/O/Ft/U/Ce` in steps 6–9. Verify: test both outside gaps, reflected axes, track conflicts, joined tracks, entry label and head, and compact retry with return channels.
- [ ] AC4 Parse plain and named groups by `At/Ie/kt` and charge hidden IDs by `Y`. Verify: test existing nodes entering a group, repeated use, empty groups, repeated names, nesting, unmatched or missing ends, illegal IDs, name collisions, conflicting membership and hidden-cost overflow. Reject invalid groups as a whole fence.
- [ ] AC5 Append one summary per group in declaration order with final labels in first membership order (`_e`). Verify: test renamed and multiline members, no enclosing rectangle, exact width, a summary one cell too wide and a summary taking the result past 300 rows (`je`, section 3). Keep source on overflow.
- [ ] AC6 The new comparisons and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` on Windows, including the ignored conhost tests.
- [ ] AC7 Update R84, R83 and R86 with tests, remaining gaps and next open work. Leave combined proof to 96. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use [Mermaid fences](../research/mermaid-fences.md), section 1, and `tests/fixtures/terminal/mermaid-fences-120x40.json`. Replay Ryuzi only. Keep the recording unchanged. Use 89’s fixture reader in `terminal_theme` at AS2 on inbox conhost with `tools/conpty-capture` and a mock Provider (ADRs 0001 and 0083). Compare fullscreen and classic in dark theme with true colour at 120×40 and 80×24, resizing before the first prompt. Submit with Enter and wait for the last paragraph. Align the visible reply rows and compare cells including spaces, foreground, background, attributes, wrapping and adjacent paragraphs. Check the composer stays unchanged and the next request carries the original reply wherever a Turn follows.

Treat rules outside the recordings as traced unit cases. If the trace differs, follow the cells, pin them in a regression test and report the difference to the orchestrator. Stop only for an irreconcilable conflict or a change requiring an ADR.

## Scope

Owns: screen/mermaid-flow. Complete section 4’s return routes and group rules.
Touches shared: Flow parsing, ranking, tracks and drawing from 93–94.
Out of scope: Changes to sequence geometry and the combined replay. Add no Mermaid control or dependency. Copy and ship no reference code or assets.

## Hints (may be stale)

Most work extends `Re` and `Ft` equivalents in the flow `layout.rs` from 94. Section 4 names the functions in `chunk-916hpqcv.js`. Use the Rust helpers from section 3’s implementation in 90.

## Open questions

None.
