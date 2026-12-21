---
id: f02-terminal-interaction/91
type: story
title: "Draw Mermaid participants and messages between them"
status: ready-for-agent
blocked_by: [90]
covers: [R85, R83, R86]
areas: [screen/mermaid-sequence]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 91: Draw Mermaid participants and messages between them

## Outcome

Demo path: Submit `sequence` and read ping between the two participant boxes in the reply.

## Why

The simplest exchange proves how text width, lifelines and message heads fit together. Spec: f02-terminal-interaction R85, R83, R86, D28.

## Interfaces

Consumes:
- `replay(launch, case) → prompt, original reply, visible rows, cell styles and clipping` (from 89)
- `diagram(statements, available cells) → kind and rows or decline` (from 90)

Produces:
- `sequence(statements, available cells) → participant and message rows or decline`. Preserve participant order, multiline labels and ordered steps for 92.

## Acceptance criteria

- [ ] AC1 Draw `sequence` and the sequence part of `pair` in `seed-full-*` and `seed-classic-*`. Verify: compare the section 1 cells from the sequence label through the following paragraph. Align that portion independently of the earlier flowchart. At 80 compare only the visible suffix of `pair`. Preserve the separate dim runs and default spaces in `seed-classic-120/pair`.
- [ ] AC2 Parse exact `sequenceDiagram`, `participant` and `actor` declarations and implicit participants in first-use order (section 5, `Ge/Bt/Ot/ue`). Verify: unit-test declaration alone, empty diagrams, duplicate and invalid IDs, 50 participants and 51 before layout (`Tt`). Known `activate` and `deactivate` add no step or bar (`Nt`). Unknown targets keep source.
- [ ] AC3 Use the first matching message operator in `Ht/Rt` order and split at the first colon. Verify: test all eight forms in both directions, receiver signs, empty and multiline text, later colons and invalid senders. Keep the whole fence on a miss or a step reserved for 92.
- [ ] AC4 Size header boxes and gaps by `se/Dt/Be`. Reserve at least text width plus four between centres, growing the last gap of a span. Verify: test unequal labels, a span over an intermediate participant, exact fit, one cell less and the 400,000-cell bound (`He`). Decline without compact retry.
- [ ] AC5 Draw headers, lifelines and steps by `He/Pe/Ct/Te`. Verify: unit-test the common header height, spare row, no footers, centred text, solid and dotted strokes, filled heads, crosses, async and open ends against section 5. Test 400 and 401 messages before layout (`Pt`) and preserve source past the cap.
- [ ] AC6 The new comparisons and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` on Windows, including the ignored conhost tests.
- [ ] AC7 Update R85, R83 and R86 with replay proof and gaps. Leave the rest of the sequence grammar to 92 and full `pair` to 96. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use [Mermaid fences](../research/mermaid-fences.md), section 1, and `tests/fixtures/terminal/mermaid-fences-120x40.json`. Replay Ryuzi only. Keep the recording unchanged. Use 89’s fixture reader in `terminal_theme` at AS2 on inbox conhost with `tools/conpty-capture` and a mock Provider (ADRs 0001 and 0083). Compare fullscreen and classic in dark theme with true colour at 120×40 and 80×24, resizing before the first prompt. Submit with Enter and wait for the last paragraph. Align the visible reply rows and compare cells including spaces, foreground, background, attributes, wrapping and adjacent paragraphs. Check the composer stays unchanged and the next request carries the original reply wherever a Turn follows.

Treat rules outside the recordings as traced unit cases. If the trace differs, follow the cells, pin them in a regression test and report the difference to the orchestrator. Stop only for an irreconcilable conflict or a change requiring an ADR.

## Scope

Owns: screen/mermaid-sequence. Implement the sequence branch for declarations and non-self messages.
Touches shared: The sequence entry point from 90 and its own `terminal_theme` cases. Leave the flow branch independent.
Out of scope: Aliases, self messages, notes, frames and numbering (92). Add no Mermaid control or dependency. Copy and ship no reference code or assets.

## Hints (may be stale)

Use a private Rust module `sequence.rs` in the terminal adapter for most changes. Section 5 names the functions in `chunk-916hpqcv.js`. Section 3 supplies the shared operations.

## Open questions

None.
