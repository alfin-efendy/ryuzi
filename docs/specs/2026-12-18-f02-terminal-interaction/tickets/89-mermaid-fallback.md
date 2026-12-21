---
id: f02-terminal-interaction/89
type: story
title: "Keep the original fence when Mermaid drawing falls back"
status: draft
blocked_by: [88]
covers: [R82]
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

The drawing path must preserve a reply when it cannot lay out the diagram. Spike 88 determines when that path runs. Spec: f02-terminal-interaction R82.

## Interfaces

Consumes:
- The activation and fallback decision and `mermaid-fences-120x40.json` (from 88).
- The existing reply Markdown renderer and mock Provider.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Before building, check the recording from 88. Record missing cases through the stock harness on conhost at 120x40 (ADRs 0001 and 0083). In fullscreen, classic and `--ax-screen-reader`, submit with Enter and return a malformed fence body, an unsupported kind and an ordinary code control. Compare default and reachable enabled launches. Verify: inspect the label, code cells, adjacent paragraphs and request text in each case. Cite `chunk-916hpqcv.js` `Fe` and `Ke` for paths the harness cannot reach.
- [ ] AC2 When drawing declines a block, pass the original text through the ordinary reply renderer. In `Fe` a failed `xe` leaves the fence intact. `Ke` passes the original message on when its text is unchanged. Verify: compare AC1 in `terminal_theme` and check that the next mock request retains the original reply.
- [ ] AC3 The fallback replay and shared transcript tests pass. Verify: run `terminal_theme`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough`.
- [ ] AC4 Add the fallback proof to R82 and keep the gap for outstanding drawing work. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Compare AS2 cells with the mock Provider's messages. Keep build 2.1.337, evidence id, cases, inputs and observations under `tests/fixtures/terminal/`. Build unreachable cases from source and name symbols and reasons in `coverage`. If a recording contradicts a finding, follow the recording, pin it with a test and report it. Stop for a decision only if recording and source disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: screen/mermaid-fallback.
Touches shared: the input to the reply renderer in `markdown.rs`.
Out of scope: implementing diagram layouts or choosing an activation mechanism.

## Open questions

Which activation path and fallback cases does the decision on 88 establish? Revisit the draft and its dependencies with the proposed drawing tickets before making it ready.
