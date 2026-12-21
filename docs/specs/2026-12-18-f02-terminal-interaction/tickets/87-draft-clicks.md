---
id: f02-terminal-interaction/87
type: story
title: "Move the draft cursor with a click"
status: ready-for-agent
blocked_by: []
covers: [R81]
areas: [composer/draft-clicks]
size: M
risk: medium
human_gate: review
runs: isolated
tracker_key: ""
tracker_url: ""
pr: ""
---

# 87: Move the draft cursor with a click

## Outcome

Demo path: Type a multiline draft, click inside an earlier word and type a marker. Read the edited word and submit it to the mock Provider.

## Why

A click inside the composer currently cannot position the next edit. Spec: f02-terminal-interaction R81.

## Interfaces

Consumes (already present):
- Mouse reports, the visible draft rows and the draft cursor.
- The composer editing replay and mock Provider requests.

Produces:
- No later ticket needs a new interface.

## Acceptance criteria

- [ ] AC1 Before building, record `draft-clicks-120x40.json` through the stock harness in fullscreen and classic. Use the cases below. Check `chunk-7efwbsvy.js` `ZRt` and its `Jk` handler for any viewport or input state the harness cannot reach. Verify: inspect the clicked cell, drawn cursor, text, selection and focus after each input. Compare the marker's position and the prompt received after Enter.
- [ ] AC2 Match the insertion position on single, wrapped, explicit and scrolled draft rows. In `ZRt`, `Jk` adds the viewport start to the local row and passes the local column to `getTypingOffset`. It converts back to a buffer offset and discounts the prefix. Verify: replay AC1 in `terminal_composer` and test the mapping at a wrap, either half of a wide character and the end of a short row.
- [ ] AC3 Match the controls for an empty draft, history search, a click outside the text and disabled clicks. `Jk` returns during history search and calls `rk` to clear footer selection before checking for empty text. Verify: compare AC1's cursor, focus and next edit. Check the mock request count before Enter and the exact text sent on submission.
- [ ] AC4 The new replay and the shared terminal tests pass. Verify: run `terminal_keybindings`, `terminal_composer`, `terminal_turn_keys`, `terminal_questions`, `terminal_selection`, `terminal_scrolling`, `terminal_screen_reader`, `terminal_tool_rows` and `terminal_walkthrough` and report the results.
- [ ] AC5 Update R81 in the ledger with the comparisons and any remaining gap. Verify: run `make docs-index`, commit the index and run `make docs-check`.

## Test seam

Use AS2 on conhost at 120x40 with the stock harness and a loopback mock Provider (ADRs 0001 and 0083). Save build 2.1.337, case file, evidence id, inputs and observations under `tests/fixtures/terminal/`. Keep raw captures outside the repository.

Use `sgr` and `raw` from stock f02-27, `driver/f02_27_cases.py`. Follow `mouse-selection-120x40.json` (`conditions`, cases `clicks` and `vars-*`). Send button 0 press and release at the same cell, one-based column then row on the wire. Locate the target in each new frame. Record mouse modes separately from the effect of injected reports. Use the clipboard stand-in.

If a recording contradicts the finding, build what it shows, pin it with a test and report the difference. For unreachable cases follow the source and cite file, symbol and reason in `coverage`. Stop for a decision only if recording and source disagree, two behaviours remain possible or an ADR must change.

## Edge cases to pin

- In separate trials click inside a word, at its start and past the final character. Repeat on both sides of a soft wrap and on the first row after Ctrl+J in `composer-editing-120x40.json` (`steps`, the draft starting with `漢字テスト`). Use unequal rows, a wide character and a draft tall enough to scroll its first row away.
- Type a distinct marker after each click to reveal the insertion point. Include the empty draft, the prompt margin and Ctrl+R history search. Leave search before submitting. Compare a transcript drag and the `vars-clicks` launch (ADR 0004).
- With a non-empty draft, press Ctrl+O twice before the click and repeat the pair after it, before typing. Capture both screens and the restored cursor each time. Use `detailed-transcript-120x40.json` (`inputs`) as the draft control.

## Scope

Owns: composer/draft-clicks.
Touches shared: `Shell::mouse` outside the transcript, before the return for an empty transcript. Use the layout of `Frame::shown_draft` and the cursor of `Draft`.
Out of scope: result clicks (86), word movement, new bindings and changes to history recall.

## Hints (may be stale)

In `chunk-7efwbsvy.js` the input box uses `onClick:O1`, the alias of `Jk` inside `ZRt`. Trace `tJn`, `getViewportStartLine`, `bufferOffset` and `Er` (`setCursorOffset`). Compare `Draft::rows`, `column_in` and `Draft::set_cursor` in `draft.rs`.

## Open questions

None.
