---
id: f02-terminal-interaction/80
type: story
title: "Keep paging and selection keys with the active renderer"
status: ready-for-agent
blocked_by: []
covers: [R7, R20, R22, R58]
areas: [screen/scroll-dispatch]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 80: Keep paging and selection keys with the active renderer

## Outcome

Demo path: Page up in a long reply, switch to classic and back, then page with rebound keys. Select reply text and clear it with Ctrl+U while a draft is present.

## Why

Classic can change a hidden offset. Scroll actions from the file can leave a page still or delete the draft when clearing a selection. Spec: f02-terminal-interaction R7, R20, R22, R58.

## Interfaces

Consumes (exists at this ticket's base):
- The Scroll profile, `transcript-keys-120x40.json` `keys`, the SGR drag of `mouse-selection-120x40.json` and the renderer switches of ticket 15.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Record `scroll-bindings-120x40.json` first with a long numbered mock reply. Compare PageUp, PageDown and Ctrl+End in classic and fullscreen. Switch with `/tui classic` from a scrolled view and back with `/tui fullscreen`, with and without paging in classic. Include a same-renderer command. In a Scroll block bind Ctrl+U to `selection:clear`, Ctrl+P to `scroll:pageUp` and Ctrl+N to `scroll:pageDown`. Try the new keys in both renderers with no list or queue. Repeat with PageUp and PageDown unbound. Try Ctrl+U with a draft before and after an SGR selection. Verify: capture first and last rows, offset inferred from the reply, selection cells, draft, cursor and modes. Check saved renderer at AS4.
- [ ] AC2 Limit transcript paging to fullscreen. On a real switch match the fresh view in AC1 and clear stale scroll and anchor together. `chunk-2h7h8xbz.js` `gm` selects fullscreen and `chunk-7efwbsvy.js` passes the renderer to `Rqe` on relaunch. Verify: compare AC1 and inspect `Shell::set_scroll` state before and after each switch. Test PageUp in classic followed by new output. Keep panel paging and same-renderer behaviour under separate controls.
- [ ] AC3 Consume `selection:clear` when it clears a selection. `chunk-xxmeht65.js` `wXt` declines when there is none. Verify: compare both Ctrl+U cases with AC1. Test that clearing changes neither draft nor kill buffer and check the unselected key against ordinary Ctrl+U.
- [ ] AC4 Give rebound page actions the recorded distance. `chunk-7efwbsvy.js` `IB` uses half the viewport height rounded down, at least one row. Verify: compare both directions against the physical keys, including the top and bottom. Unit-test odd heights, one row, clamping and the anchor after output arrives.
- [ ] AC5 Run the shared terminal cases alongside the new comparisons. Verify: run the conhost targets `terminal_renderer`, `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling`, `terminal_screen_reader`, `terminal_tool_rows`, `terminal_walkthrough` and report the results.
- [ ] AC6 Update R7, R20, R22 and R58 in the ledger with the tests, any finding the recording disproved and the gaps still open. Keep other tickets’ gaps. Verify: regenerate the index and run `make docs-check`.

## Test seam

Use the renderer, scrolling and selection replays. Keep a control for the detailed transcript and the panel above a scrolled reply. Test the invisible classic offset in the shell.

Use the stock `tools/conpty-capture` harness for AS2 on conhost at 120x40 (ADRs 0001 and 0083). Save compact observations, build 2.1.337, evidence id, inputs and steps under `tests/fixtures/terminal/`. For unreachable cases, build from source and name the file, symbol and reason in `coverage`. If a recording disproves a finding, follow the recording, pin it with a test and report the difference. Stop for a decision only if source and recording disagree, two behaviours remain possible or an ADR must change.

## Scope

Owns: screen/scroll-dispatch.
Touches shared: `Shell::bind` at selection clearing, `dispatch`, `page`, `scroll_transcript` and `composer_effects` at `Effect::Switch`.
Out of scope: Wheel acceleration, changing renderer defaults and new bindings in the template.

## Hints (may be stale)

In `shell.rs`, the later page-key match calls `page` even in classic. The switch branch changes renderer without clearing the anchor. `scroll_transcript` handles half-page names but lacks the two page names. Check `IB` and `wXt` together for predispatch.

## Open questions

None.
