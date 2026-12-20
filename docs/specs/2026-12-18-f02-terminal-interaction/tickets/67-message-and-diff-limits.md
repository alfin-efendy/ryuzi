---
id: f02-terminal-interaction/67
type: story
title: "Stop highlighting at the message and diff limits"
status: ready-for-agent
blocked_by: [64, 66]
covers: [R4]
areas: [highlight/replies, highlight/edit]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 67: Stop highlighting at the message and diff limits

## Outcome

A long reply gives the highlighting notice once and keeps later code readable. Demo path: Replay a message that spends its allowance and a diff with a long added line.

## Why

The per-call limits alone cannot reproduce exhaustion across fences or a hunk. Spec: f02-terminal-interaction R4.

## Interfaces

Consumes (exists at this ticket's base):
- `bounded(canonical, text) → {tree or plain(text, reason), spent}` (from 63)
- `line_cost(canonical, text) → dPa cost for the limiting grammar` (from 63)
- `reply_block(fence, text, label, theme, level) → styled rows and spent work` (from 64)
- `edit_rows(hunk, file, first line, theme, level, dimmed) → styled rows` (from 66)

Produces (exact, because other tickets build on it):
- No further ticket consumes this interface.

## Acceptance criteria

- [ ] AC1 Start each message with `$Sc` (4,096 + 50,000 × 24). Apply `bf`, `Vr`, `yi` and `mr` in fence order, including the streamed `Dr` and `Br` gates. Reuse a fence result, bypass plaintext and charge saved work on `fTn` cache hits. Verify: test repeated fences, a repeated draw, cached work, streamed blocks and reset at the next message.
- [ ] AC2 At zero or below, later uncached eligible blocks stay plain. With colour enabled, show the dim `ur` notice once before the first such block, “Syntax highlighting stops here. This message has more code than is highlighted at once.” Verify: compare synthetic terminal rows across exhaustion and subsequent blocks. Check silence with highlighting disabled or colour level zero.
- [ ] AC3 Truncate Edit lines before highlighting as `Q.buildRows` and `dEt` do around `pBe` (2,000). Account for `DJ`, `Y8e`, the cut boundary and the `G$t` omitted-character marker. Verify: test below, at and above the cut with marked continuations and boundary adjustments. Compare the visible tail and count.
- [ ] AC4 Accumulate `ge` costs across a hunk. Once the sum exceeds `I7r` (16,000,000), skip positive-cost lines. Later zero-cost lines remain eligible. Verify: test the boundary, a skipped line, a zero-cost successor and a new hunk. Do not treat `IJt` as a highlighting cutoff.
- [ ] AC5 Name the large message, one notice, cache charging, long-line truncation and cumulative hunk cases as source-derived in the fixture’s `coverage`. Include the unrecorded resolution, palette and override branches tested in 64–66 with source locations. Verify: review coverage against the tests and compare all ordinary case (f) blocks and Edit results in every variant at AS2.
- [ ] AC6 Update R4 with the tests, remaining gaps and next open ticket. Keep `cedar` explicit. Verify: regenerate the index and run `make docs-check`.

## Test seam

Compare case (f) of `tests/fixtures/terminal/custom-themes-and-highlighting-120x40.json` at AS2 on conhost at 120x40. Follow `codeHighlighting` inputs and variant settings. Expand each step’s `styles` over `rows`, including spaces, padding and attributes. The recording wins. Name any residual by variant, step, row, column and expected and actual style in R4. Never adjust the fixture or special-case a cell to hide a difference. The recorded blocks and hunks do not reach these limits. Use synthetic adapter inputs and rendered rows for the oversized cases and internal charges that a 120x40 recording cannot reasonably show.

## Scope

Owns: highlight/replies and highlight/edit.
Touches shared: The reply and Edit renderers and the fixture’s `coverage` after 63.
Out of scope: Changing runtime bounds, theme settings and the permission prompt.

## Hints (may be stale)

Read [highlighting-engine.md](../research/highlighting-engine.md) and [highlighting-measurements.md](../research/highlighting-measurements.md) with [ADR 0084](../../../adr/0084-run-highlight-js-in-quickjs.md). See “Limits” and `chunk-jqy333nh.js` (`mr`), `chunk-tayyysaj.js` (`fTn`), `chunk-8330a729.js` (`dEt`, `G$t`) and `chunk-h3v5g6aa.js` (`ge`). Section 8 of the measurements lists the ordinary case differences.

## Open questions

None.
