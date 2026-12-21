---
id: f02-terminal-interaction/92
type: story
title: "Draw Mermaid self messages, notes and numbered exchanges"
status: ready-for-agent
blocked_by: [91]
covers: [R85, R83]
areas: [screen/mermaid-sequence]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 92: Draw Mermaid self messages, notes and numbered exchanges

## Outcome

Demo path: Submit `exchange` and read the numbered messages between Ada and Bob, the loop rules and the note.

## Why

An exchange can change the space needed on either side of a lifeline. Spec: f02-terminal-interaction R85, R83, D28.

## Interfaces

Consumes:
- `replay(launch, case) → prompt, original reply, visible rows, cell styles and clipping` (from 89)
- `sequence(statements, available cells) → participant and message rows or decline` (from 91)

Produces:
- `sequence(statements, available cells) → complete sequence rows or decline`. Keep the same dispatch contract from 90.

## Acceptance criteria

- [ ] AC1 Draw `exchange` in `seed-full-*` and `seed-classic-*` and `notes` and `self` in `more-full-*` and `more-classic-*`. Verify: match section 1 including opposite directions, the dotted self return and cross. At 80 compare visible suffixes only for `exchange` and `more-classic-80/self`.
- [ ] AC2 Split declarations at the first literal ` as ` (`Ot/We/ue`). Apply `_/Y` from section 3 and check hidden cost after each statement. Exact `autonumber` anywhere numbers all messages from 1 on their first line only (`Bt`). Verify: test late numbering, multiline labels, duplicate implicit IDs and invalid hidden names. Test 16 and 17 hidden cells per ID and totals of 128 and 129.
- [ ] AC3 Follow `Bt/ve/Lt` for the six frame openers, three branches and exact `end`. Count each rule, note and message toward 400 steps (`Ge/Pt`). Verify: test nested frames, branches with any open frame, branches at depth zero, excess or missing ends and 400 versus 401 steps before layout. Any failure leaves the whole fence intact.
- [ ] AC4 Resolve case-insensitive notes by `_t/ue`. Apply `Dt/X/Be/he` to the side, single and spanning placements. Verify: test reversed endpoints, implicit participants, bad counts and missing colons. Check widening, the shift for a negative left edge, right overflow and omitted lifelines through note borders (`He`).
- [ ] AC5 Apply `Pe/Ct/Te` step heights, frame rules and note boxes. Reserve the room for a self message and route it four cells right, down one and back (`me/U`). Verify: test each head and stroke, multiline text, lifelines on spare rows, wider frames and refusal when a note no longer fits.
- [ ] AC6 The new comparisons and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` on Windows, including the ignored conhost tests.
- [ ] AC7 Add proof to R85 and R83. Retain unproved cases and identify the next open ticket for each row. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use [Mermaid fences](../research/mermaid-fences.md), section 1, and `tests/fixtures/terminal/mermaid-fences-120x40.json`. Replay Ryuzi only. Keep the recording unchanged. Use 89’s fixture reader in `terminal_theme` at AS2 on inbox conhost with `tools/conpty-capture` and a mock Provider (ADRs 0001 and 0083). Compare fullscreen and classic in dark theme with true colour at 120×40 and 80×24, resizing before the first prompt. Submit with Enter and wait for the last paragraph. Align the visible reply rows and compare cells including spaces, foreground, background, attributes, wrapping and adjacent paragraphs. Check the composer stays unchanged and the next request carries the original reply wherever a Turn follows.

Treat rules outside the recordings as traced unit cases. If the trace differs, follow the cells, pin them in a regression test and report the difference to the orchestrator. Stop only for an irreconcilable conflict or a change requiring an ADR.

## Scope

Owns: screen/mermaid-sequence. Complete section 5’s parser and geometry.
Touches shared: The participant records, lifelines and sequence replays from 91.
Out of scope: Flowchart layout and the combined replay (96). Add no Mermaid control or dependency. Copy and ship no reference code or assets.

## Hints (may be stale)

Use a private Rust module `sequence.rs` in the terminal adapter for most changes. Section 5 names the functions in `chunk-916hpqcv.js`. Section 3 supplies the shared operations.

## Open questions

None.
