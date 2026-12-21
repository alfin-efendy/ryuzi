---
id: f02-terminal-interaction/90
type: task
title: "Prepare Mermaid drawings for the reply renderer"
status: ready-for-agent
blocked_by: [89]
covers: [R82, R83, R86]
areas: [screen/mermaid-rewrite]
size: M
risk: high
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 90: Prepare Mermaid drawings for the reply renderer

## Outcome

The reply renderer can replace one eligible fence while keeping the rest of the message intact. Exercise `mixed` with a controlled drawing and a refusal.

## Why

Tickets 91 and 93 need one scanner, width rule and canvas. Spec: f02-terminal-interaction R82, R83, R86, D28.

## Interfaces

Consumes:
- `replay(launch, case) → prompt, original reply, visible rows, cell styles and clipping` (from 89)
- The existing reply display path and screen-reader mode.

Produces:
- `diagram(statements, available cells) → kind and rows or decline`. Dispatch to separate sequence and flow functions, each initially declining. Both receive validated statements and share section 3’s label, width and canvas operations.

## Acceptance criteria

- [ ] AC1 Rewrite only terminal reply display text outside screen-reader mode, after measuring conversation columns and before Markdown (sections 2–3, `Ke/jt/Fe`). Verify: supply controlled drawings for `list`, `mixed` and `pair` in adapter tests. Check indent, order, a failure between successes, reader bypass and untouched Conversation History. Replay 89’s `unsupported`, `malformed`, `wide` and `ordinary` with real dispatch.
- [ ] AC2 Match the whole trimmed language ignoring case. Track any open fence without nesting (`Wt/vt`). Restore the exact indent on every line. Use one more backtick than the longest run in the drawing, with a minimum of three (`Fe/$t`). Verify: test backticks and tildes, zero to three spaces, four spaces, list markers, extra info, backticks in info, shorter or mismatched closers, CR and unfinished input. Check `Pt/mr` give a dim `mermaid · flowchart` or `mermaid · sequence diagram` label and plain rows even with highlighting disabled.
- [ ] AC3 Use 80 columns only for missing or null width. Deduct two cells and the opening indent once (`Ut/Xt`). Verify: test missing and zero width, exact and insufficient room, and removal of the exact indent only on matching body lines. Keep the original fence on failure without clipping or an error row.
- [ ] AC4 Enforce section 3’s traced `Xe/je/Ue/qe` limits. Count UTF-16 units including LF and both delimiters for growth. Count only drawing rows including summaries for height. Verify: use controlled output for all three below/at/above constructions in the table (20,000 body units, 300 rows, 60,000 projected units). Test supplementary characters, two competing increases, equal replacements and shrinkage admitting a later increase.
- [ ] AC5 Apply `$e/xe` splitting and dispatch, `_` label cleanup and `Y/te` hidden costs. Verify: test quoted and nested semicolons, bare `%%` versus comment text, empty and unknown kinds, `sequenceDiagram` case, breaks and controls. Check unchanged IDs, illegal hidden IDs, 16 cells per hidden ID and 128 total, including one past each.
- [ ] AC6 Match the traced `Ae/Me/ke/w/fe` widths with the section 3 ranges and grapheme rules. Verify: table-test zero, undefined, single and double widths, selectors, joined emoji, modifiers, flags and keycaps. Reject a statement with undefined width.
- [ ] AC7 Apply section 3’s shared canvas rules (`oe/H/U/Ce/re/C/z`). Verify: test all link masks, stroke priority, rounded corners, centred multiline text, whole clusters, continuations, zero-width marks and right trimming. Reject arithmetic overflow or an area above 400,000 cells before allocation (`ne`).
- [ ] AC8 Cache by decimal columns, LF and the whole reply, even on decline (section 3, `ye`). Verify: vary columns for identical text, refresh a hit and check oldest eviction when exceeding 32 entries or 250,000 UTF-16 units. Skip key plus result above 50,000 units.
- [ ] AC9 The new comparisons and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` on Windows, including the ignored conhost tests.
- [ ] AC10 Add tests and remaining gaps to R82, R83 and R86. Keep controlled results separate from AS2 proof and point to the next open work. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use [Mermaid fences](../research/mermaid-fences.md), section 1, and `tests/fixtures/terminal/mermaid-fences-120x40.json`. Replay Ryuzi only. Keep the recording unchanged. Use 89’s fixture reader in `terminal_theme` at AS2 on inbox conhost with `tools/conpty-capture` and a mock Provider (ADRs 0001 and 0083). Compare fullscreen and classic in dark theme with true colour at 120×40 and 80×24, resizing before the first prompt. Submit with Enter and wait for the last paragraph. Align the visible reply rows and compare cells including spaces, foreground, background, attributes, wrapping and adjacent paragraphs. Check the composer stays unchanged and the next request carries the original reply wherever a Turn follows.

Treat rules outside the recordings as traced unit cases. If the trace differs, follow the cells, pin them in a regression test and report the difference to the orchestrator. Stop only for an irreconcilable conflict or a change requiring an ADR.

## Scope

Owns: screen/mermaid-rewrite. Write the shared Rust helpers in the terminal adapter (section 6).
Touches shared: The reply branches before `markdown::marked_with` and `markdown::marked`, shared with the highlighter. Reserve separate modules and replay cases for 91 and 93.
Out of scope: Diagram layouts, changes to highlighting and any switch beyond the existing screen-reader exclusion. Add no Mermaid control or dependency. Copy and ship no reference code or assets.

## Hints (may be stale)

Most work goes in a new private `mermaid.rs`. In `apps/cli/src/adapters/input/tui/view.rs`, `above_with` and `reply_rows` already deduct the margin. Keep the same effective width in both paths. Use the existing crates in section 6. A generic width call misses `Me`.

## Open questions

None.
