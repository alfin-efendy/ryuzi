---
id: f02-terminal-interaction/89
type: story
title: "Keep the original fence when Mermaid drawing falls back"
status: ready-for-agent
blocked_by: [88]
covers: [R82, R83]
areas: [screen/mermaid-fallback]
size: S
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 89: Keep the original fence when Mermaid drawing falls back

## Outcome

Demo path: Ask for a reply containing an unsupported diagram between two paragraphs. Read the original code and both paragraphs in order.

## Why

The drawing path must preserve a reply when it cannot lay out the diagram. Spec: f02-terminal-interaction R82, R83, D28.

## Interfaces

Consumes:
- The answer to spike 88 in D28 and the recorded Mermaid fences (from 88).
- The existing Markdown reply renderer and mock Provider.

Produces:
- `replay(launch, case) → prompt, original reply, visible rows, cell styles and clipping`. Pair each `expected` launch’s block keys with its named `inputs` in order. Resolve shared blocks by key for tickets 90–96.

## Acceptance criteria

- [ ] AC1 Replay `unsupported`, `malformed`, `wide` and `ordinary` in `seed-*` and `default-*` fullscreen and classic at both sizes. Replay those four cases plus `flow` and `sequence` in both reader arms separately. Replay the `stock` control (`flow`, fullscreen 120×40 only) as fresh-profile evidence. Verify: match the label, code and surrounding cells in section 1. Keep `stock` as a source baseline at the ordinary Markdown boundary when drawing lands. D28 selects `seed-*` for a new Session.
- [ ] AC2 When drawing declines a block, pass the original text through the ordinary reply renderer. In `Fe` a failed `xe` leaves the fence intact. `Ke` passes the original message on when its text is unchanged. Verify: compare AC1 in `terminal_theme` and check that the next mock request retains the original reply.
- [ ] AC3 The fallback replay and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough`.
- [ ] AC4 Add only the baseline proof to R82 and R83. Leave drawing and active refusal open for 90–96 and point both rows at 90. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use [Mermaid fences](../research/mermaid-fences.md), section 1, and `tests/fixtures/terminal/mermaid-fences-120x40.json`. Replay Ryuzi only. Keep the recording unchanged. Run the ignored `terminal_theme` tests at AS2 through `tools/conpty-capture` on inbox conhost with a mock Provider (ADRs 0001 and 0083). Start at 120×40 and resize to 80×24 before the first prompt for `-80`. Submit with Enter, wait for the last paragraph and check the composer is unchanged. Align visible rows and compare wrapping, foreground, background and attributes including spaces. Substitute only Ryuzi’s identity in the reader output. Compare `seed-reader-*` and `default-reader-*` with `--ax-screen-reader`. Match the fixture’s dark theme and true colour in the visual launches.

Treat rules outside the recordings as traced unit cases. If the trace differs, follow the cells, pin them in a regression test and report the difference to the orchestrator. Stop only for an irreconcilable conflict or a change requiring an ADR.

## Scope

Owns: screen/mermaid-fallback. Build the shared fixture reader and baseline replay.
Touches shared: The ordinary reply path in `markdown.rs` and the theme test harness.
Out of scope: Layouts and proving a live renderer declined a block (96). Add no Mermaid control or dependency. Copy and ship no reference code or assets.

## Hints (may be stale)

The main change belongs in `apps/cli/tests/terminal_theme.rs`. See `common::shell` for cell styles and waits. Sections 2–3 trace build 2.1.337’s `chunk-916hpqcv.js` functions `Ke`, `Fe` and `xe`. The fixture covers adjacent Turns only. Use a separate follow-up for a final input with no recorded successor and label it synthetic.

## Open questions

None.
